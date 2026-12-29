import { Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ForgotPassword() {
    const t = useT();
    const form = useForm({ email: '' });

    useEffect(() => {
        const email = sessionStorage.getItem('reset-email');
        if (email) form.setData('email', email);
        sessionStorage.removeItem('reset-email');
        // Once, on arrival from the login form.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    return (
        <GuestLayout title={t('password.forgot_title')} variant="focused">
            <h1 className="title-page label-icon">
                <AppIcon name="mail-forward" />
                {t('password.forgot_title')}
            </h1>
            <p className="muted">{t('password.forgot_text')}</p>
            <p className="muted">{t('password.why_not_sent')}</p>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/forgot-password');
                }}
                className="form-stack"
            >
                <Field
                    label={t('field.email')}
                    name="email"
                    icon="mail"
                    type="email"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <Button icon="send" disabled={form.processing} className="w-full">
                    {t('password.send_link')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/account-recovery" className="link">
                    <AppIcon name="mail" />
                    {t('recovery.link')}
                </Link>
            </p>
            <p className="text-center">
                <Link href="/login" className="link">
                    <AppIcon name="arrow-left" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
