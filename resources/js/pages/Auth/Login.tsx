import { Link, useForm } from '@inertiajs/react';

import { Button, buttonClass, Field } from '../../components/ui';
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
                className="form-stack"
                noValidate
            >
                <Field
                    label={t('field.login')}
                    hideLabel
                    type="text"
                    autoCapitalize="none"
                    spellCheck={false}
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
                <label className="check">
                    <input
                        type="checkbox"
                        name="remember"
                        checked={form.data.remember}
                        onChange={(event) => form.setData('remember', event.target.checked)}
                    />
                    {t('auth.remember')}
                </label>
                <p className="muted">{t('auth.shared_computer')}</p>
                <Button disabled={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/forgot-password" className="link">
                    {t('auth.forgot_password')}
                </Link>
            </p>
            <hr className="divider" />
            <p className="text-center">
                <Link href="/register" className={buttonClass('success')}>
                    {t('auth.create_account')}
                </Link>
            </p>
        </GuestLayout>
    );
}
