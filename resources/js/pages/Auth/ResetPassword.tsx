import { useForm } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ResetPassword({ token, email }: { token: string; email: string }) {
    const t = useT();
    const form = useForm({ token, email, password: '', password_confirmation: '' });

    return (
        <GuestLayout title={t('password.reset_title')}>
            <h1 className="text-xl font-bold">{t('password.reset_title')}</h1>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/reset-password', { onError: () => form.reset('password', 'password_confirmation') });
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
                <Field
                    label={t('field.new_password')}
                    name="password"
                    icon="password"
                    type="password"
                    autoComplete="new-password"
                    required
                    value={form.data.password}
                    onChange={(event) => form.setData('password', event.target.value)}
                    error={form.errors.password}
                />
                <Field
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    icon="password"
                    type="password"
                    autoComplete="new-password"
                    required
                    value={form.data.password_confirmation}
                    onChange={(event) => form.setData('password_confirmation', event.target.value)}
                />
                <Button icon="save" disabled={form.processing} className="w-full">
                    {t('password.reset_submit')}
                </Button>
            </form>
        </GuestLayout>
    );
}
