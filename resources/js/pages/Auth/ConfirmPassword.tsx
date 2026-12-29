import { Link, useForm } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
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
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/confirm-password', { onFinish: () => form.reset() });
                }}
                className="form-stack"
            >
                <Field
                    label={t('field.password')}
                    name="password"
                    icon="password"
                    type="password"
                    autoComplete="current-password"
                    required
                    autoFocus
                    value={form.data.password}
                    onChange={(event) => form.setData('password', event.target.value)}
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
