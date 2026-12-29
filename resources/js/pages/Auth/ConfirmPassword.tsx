import { Link, useForm } from '@inertiajs/react';

import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ConfirmPassword() {
    const t = useT();
    const form = useForm({ password: '' });

    return (
        <GuestLayout title={t('confirm.title')}>
            <h1 className="text-xl font-bold">{t('confirm.title')}</h1>
            <p className="muted">{t('confirm.text')}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/confirm-password', { onFinish: () => clearSecrets(form, 'password') });
                }}
                className="form-stack"
                noValidate
            >
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="current-password"
                    required
                    autoFocus
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <Button disabled={form.processing} className="w-full">
                    {t('common.confirm')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/" className="link">
                    {t('common.cancel')}
                </Link>
            </p>
        </GuestLayout>
    );
}
