import { Link, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Button, Field } from '../../components/ui';
import { useDesktopFocus } from '../../lib/focus';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function ForgotPassword() {
    const t = useT();
    const form = useForm({ email: '' });
    useDesktopFocus('email');

    useEffect(() => {
        const email = sessionStorage.getItem('reset-email');
        if (email) form.setData('email', email);
        sessionStorage.removeItem('reset-email');
        // Once, on arrival from the login form.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    return (
        <>
            <Form
                title={t('password.forgot_title')}
                level={1}
                icon="mail-forward"
                intro={
                    <>
                        <p className="muted">{t('password.forgot_text')}</p>
                        <p className="muted">{t('password.why_not_sent')}</p>
                    </>
                }
                onSubmit={() => {
                    form.post('/forgot-password');
                }}
            >
                <Field
                    label={t('field.email')}
                    name="email"
                    icon="mail"
                    type="email"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <Button icon="send" busy={form.processing} className="w-full">
                    {t('password.send_link')}
                </Button>
            </Form>
            <p className="text-center">
                <Link href="/account-recovery" className="link">
                    <AppIcon name="mail" />
                    {t('recovery.link')}
                </Link>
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

ForgotPassword.layout = inGuest((_, t) => ({ title: t('password.forgot_title'), variant: 'focused' }));
