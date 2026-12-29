import { Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';
import { carriedEmail, dropCarriedEmail } from '../../lib/prefill';

export default function ForgotPassword() {
    const t = useT();
    const form = useForm({ email: carriedEmail() });
    useEffect(dropCarriedEmail, []);

    return (
        <GuestLayout title={t('password.forgot_title')}>
            <h1 className="text-xl font-bold">{t('password.forgot_title')}</h1>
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
                    {t('password.send_link')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/account-recovery" className="link">
                    {t('recovery.link')}
                </Link>
            </p>
            <p className="text-center">
                <Link href="/login" className="link">
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
