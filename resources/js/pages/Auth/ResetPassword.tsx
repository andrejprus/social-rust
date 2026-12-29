import { useForm } from '@inertiajs/react';

import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ResetPassword({
    token,
    email,
    passwordPolicy,
}: {
    token: string;
    email: string;
    passwordPolicy: PasswordPolicy;
}) {
    const t = useT();
    const form = useForm({ token, email, password: '', password_confirmation: '' });

    return (
        <GuestLayout title={t('password.reset_title')}>
            <h1 className="text-xl font-bold">{t('password.reset_title')}</h1>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/reset-password', {
                        onSuccess: () => clearSecrets(form, 'password', 'password_confirmation'),
                        onError: () => clearSecrets(form, 'password', 'password_confirmation'),
                    });
                }}
                className="form-stack"
            >
                <Field
                    label={t('field.email')}
                    name="email"
                    icon="mail"
                    type="email"
                    autoComplete="username"
                    readOnly
                    value={form.data.email}
                    error={form.errors.email}
                />
                <PasswordField
                    label={t('field.new_password')}
                    name="password"
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={form.data.email}
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    autoComplete="new-password"
                    required
                    repeats={form.data.password}
                    value={form.data.password_confirmation}
                    onChange={(value) => form.setData('password_confirmation', value)}
                    error={form.errors.password_confirmation}
                />
                <Button icon="save" disabled={form.processing} className="w-full">
                    {t('password.reset_submit')}
                </Button>
            </form>
        </GuestLayout>
    );
}
