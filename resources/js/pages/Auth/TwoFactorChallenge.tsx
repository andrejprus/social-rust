import { Link, useForm } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function TwoFactorChallenge() {
    const t = useT();
    const form = useForm({ code: '' });

    return (
        <GuestLayout title={t('two_factor.challenge_title')} variant="focused">
            <h1 className="title-page">{t('two_factor.challenge_title')}</h1>
            <p className="muted">{t('two_factor.challenge_text')}</p>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/two-factor-challenge', { onError: () => form.reset() });
                }}
                className="form-stack"
            >
                <Field
                    label={t('field.code')}
                    name="code"
                    icon="code"
                    autoComplete="one-time-code"
                    required
                    autoFocus
                    data-autofocus
                    value={form.data.code}
                    onChange={(event) => form.setData('code', event.target.value)}
                    error={form.errors.code}
                />
                <Button icon="login" busy={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/login" className="link">
                    <AppIcon name="arrow-left" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
