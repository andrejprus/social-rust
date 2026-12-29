import { Link, useForm } from '@inertiajs/react';

import { Button, buttonClass, Field, linkClass } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function Login() {
    const t = useT();
    const form = useForm({ email: '', password: '', remember: false });

    return (
        <GuestLayout title={t('auth.login')}>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/login', { onFinish: () => form.reset('password') });
                }}
                className="space-y-3"
            >
                <Field
                    label={t('field.email')}
                    hideLabel
                    type="email"
                    name="email"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <Field
                    label={t('field.password')}
                    hideLabel
                    type="password"
                    name="password"
                    autoComplete="current-password"
                    required
                    value={form.data.password}
                    onChange={(event) => form.setData('password', event.target.value)}
                    error={form.errors.password}
                />
                <label className="flex min-h-11 items-center gap-2 text-sm">
                    <input
                        type="checkbox"
                        name="remember"
                        className="h-4 w-4 accent-orange-700"
                        checked={form.data.remember}
                        onChange={(event) => form.setData('remember', event.target.checked)}
                    />
                    {t('auth.remember')}
                </label>
                <Button disabled={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/forgot-password" className={linkClass}>
                    {t('auth.forgot_password')}
                </Link>
            </p>
            <hr className="border-black/10 dark:border-white/10" />
            <p className="text-center">
                <Link href="/register" className={buttonClass('success')}>
                    {t('auth.create_account')}
                </Link>
            </p>
        </GuestLayout>
    );
}
