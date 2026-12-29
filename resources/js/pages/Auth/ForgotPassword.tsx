import { Link, useForm } from '@inertiajs/react';

import { Button, Field, linkClass, mutedClass } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ForgotPassword() {
    const t = useT();
    const form = useForm({ email: '' });

    return (
        <GuestLayout title={t('password.forgot_title')}>
            <h1 className="text-xl font-bold">{t('password.forgot_title')}</h1>
            <p className={mutedClass}>{t('password.forgot_text')}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/forgot-password');
                }}
                className="space-y-3"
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
                <Link href="/login" className={linkClass}>
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
