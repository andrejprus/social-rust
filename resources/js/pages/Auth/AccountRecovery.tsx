import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Button, Field, TextArea } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function AccountRecovery() {
    const t = useT();
    const form = useForm({ account_email: '', contact_email: '', details: '' });

    return (
        <>
            <Form
                title={t('recovery.title')}
                level={1}
                icon="mail-forward"
                intro={<p className="muted">{t('recovery.text')}</p>}
                onSubmit={() => {
                    form.post('/account-recovery', { onSuccess: () => form.reset() });
                }}
            >
                <Field
                    label={t('field.account_email')}
                    name="account_email"
                    icon="user"
                    type="email"
                    autoComplete="username"
                    required
                    value={form.data.account_email}
                    onChange={(event) => form.setData('account_email', event.target.value)}
                    error={form.errors.account_email}
                />
                <Field
                    label={t('field.contact_email')}
                    name="contact_email"
                    icon="mail"
                    type="email"
                    autoComplete="email"
                    required
                    value={form.data.contact_email}
                    onChange={(event) => form.setData('contact_email', event.target.value)}
                    error={form.errors.contact_email}
                />
                <TextArea
                    icon="about"
                    label={t('field.recovery_details')}
                    name="details"
                    maxLength={1000}
                    required
                    value={form.data.details}
                    onChange={(event) => form.setData('details', event.target.value)}
                    error={form.errors.details}
                />
                <Button icon="send" busy={form.processing} className="w-full">
                    {t('recovery.submit')}
                </Button>
            </Form>
            <p className="text-center">
                <Link href="/login" className="link gap-1.5">
                    <AppIcon name="back" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </>
    );
}

AccountRecovery.layout = inGuest((_, t) => ({ title: t('recovery.title'), variant: 'focused' }));
