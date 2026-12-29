import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Button, Field, TextArea } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function AccountRecovery() {
    const t = useT();
    const form = useForm({ account_email: '', contact_email: '', details: '' });

    return (
        <GuestLayout title={t('recovery.title')} variant="focused">
            <h1 className="title-page label-icon">
                <AppIcon name="mail-forward" />
                {t('recovery.title')}
            </h1>
            <p className="muted">{t('recovery.text')}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/account-recovery', { onSuccess: () => form.reset() });
                }}
                className="form-stack"
                noValidate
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
                <Button disabled={form.processing} className="w-full">
                    <AppIcon name="send" />
                    {t('recovery.submit')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/login" className="link gap-1.5">
                    <AppIcon name="arrow-left" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
