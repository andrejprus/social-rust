import { Link, useForm } from '@inertiajs/react';
import { useState } from 'react';

import { Form } from '../../components/Form';
import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function TwoFactorChallenge() {
    const t = useT();
    const form = useForm({ code: '' });
    const [recovery, setRecovery] = useState(false);
    const change = () => {
        setRecovery(!recovery);
        form.reset();
        form.clearErrors();
    };

    return (
        <>
            <Form
                title={t('two_factor.challenge_title')}
                level={1}
                action="/two-factor-challenge"
                intro={
                    <p className="muted">{t(recovery ? 'two_factor.recovery_text' : 'two_factor.challenge_text')}</p>
                }
                onSubmit={() => {
                    form.post('/two-factor-challenge', { onError: () => form.reset() });
                }}
            >
                <Field
                    // A field of its own for each kind, so the right keyboard opens.
                    key={recovery ? 'recovery' : 'app'}
                    label={t(recovery ? 'two_factor.recovery_code' : 'field.code')}
                    name="code"
                    icon={recovery ? 'key' : 'code'}
                    inputMode={recovery ? 'text' : 'numeric'}
                    autoComplete={recovery ? 'off' : 'one-time-code'}
                    autoCapitalize="none"
                    spellCheck={false}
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
                <Button type="button" variant="link" icon={recovery ? 'code' : 'key'} onClick={change}>
                    {t(recovery ? 'two_factor.app_code' : 'two_factor.use_recovery')}
                </Button>
            </p>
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
