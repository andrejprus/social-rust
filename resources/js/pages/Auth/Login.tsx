import { Link, router, useForm } from '@inertiajs/react';

import { Checkbox } from '../../components/Choice';
import { Form } from '../../components/Form';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button, buttonClass, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { useAction } from '../../lib/action';
import { useDesktopFocus } from '../../lib/focus';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function Login({ verifying }: { verifying?: string | null }) {
    const t = useT();
    const action = useAction();
    const form = useForm({ email: '', password: '', remember: false });
    useDesktopFocus('email');

    return (
        <>
            {verifying && (
                <div className="form-stack">
                    <p className="muted">{t('verify.sign_in_hint')}</p>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="clear"
                        busy={action.running !== null}
                        onClick={() => router.post('/email/verify/cancel', { flow: verifying }, action.track('cancel'))}
                    >
                        {t('common.cancel')}
                    </Button>
                </div>
            )}
            <Form
                title={t('auth.login')}
                level={1}
                action="/login"
                onSubmit={() => {
                    form.post('/login', { onFinish: () => clearSecrets(form, 'password') });
                }}
            >
                <Field
                    label={t('field.login')}
                    type="text"
                    autoCapitalize="none"
                    spellCheck={false}
                    name="email"
                    icon="user"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="current-password"
                    required
                    value={form.data.password}
                    onChange={(value) => {
                        form.setData('password', value);
                        form.clearErrors('password');
                    }}
                    error={form.errors.password}
                />
                <Checkbox
                    label={t('auth.remember')}
                    name="remember"
                    checked={form.data.remember}
                    onChange={(event) => form.setData('remember', event.target.checked)}
                />
                <p className="muted">{t('auth.shared_computer')}</p>
                <Button icon="login" busy={form.processing} className="w-full">
                    {t('auth.login')}
                </Button>
            </Form>
            <p className="text-center">
                <Link
                    href="/forgot-password"
                    className="link"
                    onClick={() => {
                        // Carried to the reset form without entering a URL.
                        // Only what is an address: a handle, or half of one, would have to be erased.
                        const email = form.data.email.trim();
                        if (/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) sessionStorage.setItem('reset-email', email);
                    }}
                >
                    <AppIcon name="key" />
                    {t('auth.forgot_password')}
                </Link>
            </p>
            <hr className="divider" />
            <div className="space-y-2 text-center">
                <p className="muted">{t('auth.new_here')}</p>
                <Link href="/register" className={`${buttonClass('secondary')} w-full`}>
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </Link>
            </div>
        </>
    );
}

Login.layout = inGuest((_, t) => ({ title: t('auth.login') }));
