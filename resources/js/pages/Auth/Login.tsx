import { Link, useForm } from '@inertiajs/react';

import { Checkbox } from '../../components/Choice';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button, buttonClass, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function Login() {
    const t = useT();
    const form = useForm({ email: '', password: '', remember: false });

    return (
        <GuestLayout title={t('auth.login')}>
            <h1 className="title-page">{t('auth.login')}</h1>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/login', { onFinish: () => clearSecrets(form, 'password') });
                }}
                className="form-stack"
            >
                <Field
                    label={t('field.login')}
                    type="text"
                    autoCapitalize="none"
                    spellCheck={false}
                    name="email"
                    icon="user"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="current-password"
                    required
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <Checkbox
                    label={t('auth.remember')}
                    name="remember"
                    checked={form.data.remember}
                    onChange={(event) => form.setData('remember', event.target.checked)}
                />
                <p className="muted">{t('auth.shared_computer')}</p>
                <Button icon="login" disabled={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </form>
            <p className="text-center">
                <Link
                    href="/forgot-password"
                    className="link"
                    onClick={() => {
                        // Carried to the reset form without entering a URL.
                        if (form.data.email.includes('@'))
                            sessionStorage.setItem('reset-email', form.data.email.trim());
                    }}
                >
                    <AppIcon name="key" />
                    {t('auth.forgot_password')}
                </Link>
            </p>
            <hr className="divider" />
            <div className="space-y-2 text-center">
                <p className="muted">{t('auth.new_here')}</p>
                <Link href="/register" className={`${buttonClass('secondary')} w-full`}>
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </Link>
            </div>
        </GuestLayout>
    );
}
