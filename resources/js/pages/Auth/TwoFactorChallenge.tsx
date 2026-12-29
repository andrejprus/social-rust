import { Link, useForm } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function TwoFactorChallenge() {
    const t = useT();
    const form = useForm({ code: '' });

    return (
        <GuestLayout title={t('two_factor.challenge_title')}>
            <h1 className="text-xl font-bold">{t('two_factor.challenge_title')}</h1>
            <p className="muted">{t('two_factor.challenge_text')}</p>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/two-factor-challenge', { onError: () => form.reset() });
                }}
                className="form-stack"
                noValidate
            >
                <Field
                    label={t('field.code')}
                    name="code"
                    autoComplete="one-time-code"
                    required
                    autoFocus
                    value={form.data.code}
                    onChange={(event) => form.setData('code', event.target.value)}
                    error={form.errors.code}
                />
                <Button disabled={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/login" className="link">
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </GuestLayout>
    );
}
