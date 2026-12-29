import { Link, useForm } from '@inertiajs/react';

import { Form } from '../../components/Form';
import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function TwoFactorChallenge() {
    const t = useT();
    const form = useForm({ code: '' });

    return (
        <>
            <Form
                title={t('two_factor.challenge_title')}
                level={1}
                intro={<p className="muted">{t('two_factor.challenge_text')}</p>}
                onSubmit={() => {
                    form.post('/two-factor-challenge', { onError: () => form.reset() });
                }}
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
            </Form>
            <p className="text-center">
                <Link href="/login" className="link">
                    <AppIcon name="back" />
                    {t('auth.back_to_login')}
                </Link>
            </p>
        </>
    );
}

TwoFactorChallenge.layout = inGuest((_, t) => ({ title: t('two_factor.challenge_title'), variant: 'focused' }));
