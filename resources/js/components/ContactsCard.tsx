import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { ConfirmDialog } from './Dialog';
import { Form } from './Form';
import { LiveCheck, quietly } from './LiveCheck';
import { Button, Field } from './ui';

export interface Contact {
    id: number;
    kind: 'backup_email' | 'phone';
    value: string;
    verified: boolean;
    bounced: boolean;
}

type Asked = { contact: Contact; act: 'remove' | 'primary' };

function Code({ contact }: { contact: Contact }) {
    const t = useT();
    const form = useForm({ code: '' });
    const action = useAction();
    const url = `/settings/contacts/${contact.id}`;

    return (
        <Form
            title={t('credentials.backup_code_title', { email: contact.value })}
            level={3}
            action={`${url}/verification`}
            onSubmit={() =>
                form.post(`${url}/verification`, { preserveScroll: true, onSuccess: () => form.setData('code', '') })
            }
        >
            <Field
                label={t('credentials.code')}
                name="code"
                icon="key"
                autoComplete="one-time-code"
                autoCapitalize="characters"
                spellCheck={false}
                required
                value={form.data.code}
                onChange={(event) => form.setData('code', event.target.value)}
                error={form.errors.code}
            />
            <div className="flex flex-wrap gap-2">
                <Button icon="check" busy={form.processing}>
                    {t('credentials.confirm')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="send"
                    busy={action.running !== null}
                    onClick={() => router.post(`${url}/code`, {}, action.track('resend', { preserveScroll: true }))}
                >
                    {t('credentials.resend')}
                </Button>
            </div>
        </Form>
    );
}

function Row({ contact, ask }: { contact: Contact; ask: (asked: Asked) => void }) {
    const t = useT();
    const backup = contact.kind === 'backup_email';
    const state = !backup
        ? 'credentials.unverified_phone'
        : contact.bounced
          ? 'credentials.bounced'
          : contact.verified
            ? 'credentials.verified'
            : 'credentials.unverified';

    return (
        <li className="space-y-2">
            <p className="label-icon break-all">
                <AppIcon name={backup ? 'mail' : 'phone'} />
                {contact.value}
            </p>
            <p className="muted">{t(state)}</p>
            <div className="flex flex-wrap gap-2">
                {backup && contact.verified && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="move"
                        aria-label={t('credentials.make_primary_of', { value: contact.value })}
                        onClick={() => ask({ contact, act: 'primary' })}
                    >
                        {t('credentials.make_primary')}
                    </Button>
                )}
                <Button
                    type="button"
                    variant="secondary"
                    icon="delete"
                    aria-label={t('credentials.remove_of', { value: contact.value })}
                    onClick={() => ask({ contact, act: 'remove' })}
                >
                    {t('credentials.remove')}
                </Button>
            </div>
            {backup && !contact.verified && <Code contact={contact} />}
        </li>
    );
}

/** Adds one address or number; the field is checked as it is typed. */
function Add({ field, title }: { field: 'email' | 'phone'; title: string }) {
    const t = useT();
    const form = useForm('post', '/settings/contacts', { [field]: '' });
    const phone = field === 'phone';
    const email = usePage().props.user!.email;
    const same = !phone && String(form.data[field]).trim().toLowerCase() === email.toLowerCase();

    return (
        <Form
            title={title}
            level={3}
            intro={<p className="muted">{t(phone ? 'credentials.phone_hint' : 'credentials.backup_hint')}</p>}
            onSubmit={() =>
                form.post('/settings/contacts', { preserveScroll: true, onSuccess: () => form.setData(field, '') })
            }
        >
            <Field
                label={t(phone ? 'credentials.phone' : 'credentials.backup_email')}
                name={phone ? 'phone' : 'backup_email'}
                icon={phone ? 'phone' : 'mail'}
                type={phone ? 'tel' : 'email'}
                autoComplete={phone ? 'tel' : 'email'}
                required
                value={form.data[field]}
                onChange={(event) => form.setData(field, event.target.value)}
                onBlur={() => form.data[field] && !same && form.validate(field, quietly)}
                error={same ? t('credentials.same_address') : form.errors[field]}
            />
            <LiveCheck busy={form.validating} />
            <Button icon="create" busy={form.processing}>
                {t(phone ? 'credentials.add_phone' : 'credentials.add_backup')}
            </Button>
        </Form>
    );
}

/** The other ways to reach the owner: backup addresses and a phone number. */
export function ContactsCard({ contacts }: { contacts: Contact[] }) {
    const t = useT();
    const [asked, setAsked] = useState<Asked | null>(null);
    const action = useAction();
    const removing = asked?.act === 'remove';

    const done = action.track('contact', { preserveScroll: true, onFinish: () => setAsked(null) });
    const confirm = () => {
        const url = `/settings/contacts/${asked!.contact.id}`;
        if (removing) router.delete(url, done);
        else router.put(`${url}/primary`, {}, done);
    };

    return (
        <section className="card-body form-stack" aria-labelledby="contacts">
            <h2 id="contacts" className="title-card">
                {t('credentials.contacts')}
            </h2>
            {contacts.length === 0 ? (
                <p className="muted">{t('credentials.no_contacts')}</p>
            ) : (
                <ul className="space-y-4">
                    {contacts.map((contact) => (
                        <Row key={contact.id} contact={contact} ask={setAsked} />
                    ))}
                </ul>
            )}
            <Add field="email" title={t('credentials.add_backup')} />
            <Add field="phone" title={t('credentials.add_phone')} />
            <ConfirmDialog
                open={asked !== null}
                title={t(removing ? 'credentials.remove_title' : 'credentials.primary_title')}
                text={
                    asked
                        ? t(removing ? 'credentials.remove_text' : 'credentials.primary_text', {
                              value: asked.contact.value,
                          })
                        : ''
                }
                confirmLabel={t(removing ? 'credentials.remove' : 'credentials.make_primary')}
                icon={removing ? 'delete' : 'move'}
                variant={removing ? 'danger' : 'primary'}
                busy={action.running !== null}
                onConfirm={confirm}
                onClose={() => setAsked(null)}
            />
        </section>
    );
}
