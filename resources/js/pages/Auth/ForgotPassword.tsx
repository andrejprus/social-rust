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
        <GuestLayout title={t('password.forgot_title')}>
            <h1 className="label-icon text-xl font-bold">
                <AppIcon name="mail-forward" />
                {t('password.forgot_title')}
            </h1>
            <p className="muted">{t('password.forgot_text')}</p>
            <p className="muted">{t('password.why_not_sent')}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/forgot-password');
                }}
                className="form-stack"
                noValidate
            >
                <Field
                    label={t('field.email')}
                    name="email"
                    type="email"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <Button disabled={form.processing} className="w-full">
                    <AppIcon name="send" />
                    {t('password.send_link')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/account-recovery" className="link gap-1.5">
                    <AppIcon name="mail" />
                    {t('recovery.link')}
                </Link>
            </p>
            <p className="text-center">
                <Link href="/login" className="link gap-1.5">
                    <AppIcon name="arrow-left" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
