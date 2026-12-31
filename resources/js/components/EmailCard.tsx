import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import { ConfirmDialog } from './Dialog';
import { FormCard } from './Form';
import { LiveCheck, quietly } from './LiveCheck';
import { Button, Field } from './ui';
import { When } from './When';

export interface PendingChange {
    id: string;
    kind: string;
    stage: 'await_old' | 'await_new';
    newEmail: string;
    expiresAt: string;
}

function Pending({ change, email }: { change: PendingChange; email: string }) {
    const t = useT();
    const form = useForm({ code: '' });
    const action = useAction();
    const [cancelling, setCancelling] = useState(false);
    const url = `/settings/changes/${change.id}`;
    const old = change.stage === 'await_old';

    return (
        <FormCard
            title={t('settings.change_email')}
            intro={
                <>
                    <p className="break-words">{t('credentials.pending', { current: email, next: change.newEmail })}</p>
                    <p className="muted break-words">
                        {change.kind === 'email_swap'
                            ? t('credentials.await_swap', { email })
                            : old
                              ? t('credentials.await_old', { email })
                              : t('credentials.await_new', { email: change.newEmail })}
                    </p>
                    <p className="muted">
                        <When text="credentials.expires" at={change.expiresAt} time />
                    </p>
                </>
            }
            action={`${url}/confirmation`}
            onSubmit={() =>
                form.post(`${url}/confirmation`, {
                    preserveScroll: true,
                    onSuccess: () => form.setData('code', ''),
                })
            }
            after={
                <ConfirmDialog
                    open={cancelling}
                    title={t('credentials.cancel_title')}
                    text={t('credentials.cancel_text', { email })}
                    confirmLabel={t('credentials.cancel')}
                    busy={action.running !== null}
                    onClose={() => setCancelling(false)}
                    onConfirm={() =>
                        router.delete(
                            url,
                            action.track('cancel', { preserveScroll: true, onFinish: () => setCancelling(false) }),
                        )
                    }
                />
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
                    busy={action.running === 'resend'}
                    onClick={() => router.post(`${url}/code`, {}, action.track('resend', { preserveScroll: true }))}
                >
                    {t('credentials.resend')}
                </Button>
                <Button type="button" variant="link" icon="clear" onClick={() => setCancelling(true)}>
                    {t('credentials.cancel')}
                </Button>
            </div>
        </FormCard>
    );
}

/** The address of the account: a change waiting for its codes, or the form that starts one. */
export function EmailCard({ change, verifiedAt }: { change: PendingChange | null; verifiedAt?: string | null }) {
    const t = useT();
    const email = usePage().props.user!.email;
    const form = useForm('put', '/settings/email', { email: '' });
    const same = form.data.email.trim().toLowerCase() === email.toLowerCase();

    return change ? (
        <Pending change={change} email={email} />
    ) : (
        <FormCard
            title={t('settings.change_email')}
            intro={
                <div>
                    <p className="muted">{t('credentials.current')}</p>
                    <p className="break-all" data-account-email>
                        {email}
                    </p>
                    {verifiedAt && (
                        <p className="muted">
                            <When text="verify.confirmed_at" at={verifiedAt} time />
                        </p>
                    )}
                </div>
            }
            onSubmit={() =>
                form.put('/settings/email', { preserveScroll: true, onSuccess: () => form.setData('email', '') })
            }
        >
            <Field
                label={t('credentials.new_email')}
                name="email"
                icon="mail"
                type="email"
                autoComplete="email"
                required
                value={form.data.email}
                onChange={(event) => form.setData('email', event.target.value)}
                onBlur={() => form.data.email && !same && form.validate('email', quietly)}
                error={same ? t('credentials.same_address') : form.errors.email}
            />
            <LiveCheck busy={form.validating} />
            <p className="muted">{t('settings.change_email_hint')}</p>
            <Button icon="save" busy={form.processing}>
                {t('credentials.change')}
            </Button>
        </FormCard>
    );
}
