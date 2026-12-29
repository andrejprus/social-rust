import { Link, useForm } from '@inertiajs/react';

import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ConfirmPassword() {
    const t = useT();
    const form = useForm({ password: '' });

    return (
        <GuestLayout title={t('confirm.title')} variant="focused">
            <h1 className="title-page">{t('confirm.title')}</h1>
            <p className="muted">{t('confirm.text')}</p>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/confirm-password', { onFinish: () => clearSecrets(form, 'password') });
                }}
                className="form-stack"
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
                <Button icon="check" disabled={form.processing} className="w-full">
                    {t('common.confirm')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/" className="link">
                    <AppIcon name="clear" />
                    {t('common.cancel')}
                </Link>
            </p>
        </GuestLayout>
    );
}
