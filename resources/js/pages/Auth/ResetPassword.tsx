import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

/** The secret arrives after the `#`, which the browser keeps to itself. */
export default function ResetPassword({
    link,
    passwordPolicy,
}: {
    link: string;
    passwordPolicy: PasswordPolicy | null;
}) {
    const t = useT();
    const form = useForm({ link, token: '', email: '', password: '', password_confirmation: '' });
    const [read, setRead] = useState(false);
    form.transform((data) => ({ ...data, policy_version: passwordPolicy?.version }));

    useEffect(() => {
        const secret = new URLSearchParams(window.location.hash.slice(1));
        const token = secret.get('token');
        const email = secret.get('email');
        if (token && email) {
            form.setData((data) => ({ ...data, token, email }));
            // Takes the secret out of the address bar and this history entry.
            router.replace({ url: window.location.pathname, preserveState: true, preserveScroll: true });
        }
        setRead(true);
        // Once, when the link is opened.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, []);

    if (read && form.data.token === '') {
        return (
            <>
                <h1 className="title-page label-icon">
                    <AppIcon name="mail-forward" />
                    {t('password.reset_title')}
                </h1>
                <p className="muted">{t('password.incomplete_link')}</p>
                <Link href="/forgot-password" className={`${buttonClass()} w-full`}>
                    <AppIcon name="send" />
                    {t('password.send_link')}
                </Link>
            </>
        );
    }

    const clear = () => clearSecrets(form, 'password', 'password_confirmation');

    return (
        <>
            <Form
                title={t('password.reset_title')}
                level={1}
                action="/reset-password"
                icon="mail-forward"
                onSubmit={() => {
                    form.post('/reset-password', {
                        onSuccess: clear,
                        onError: (errors) => {
                            if (errors.password) clear();
                            else if (errors.password_confirmation) clearSecrets(form, 'password_confirmation');
                        },
                    });
                }}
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
                {form.errors.email && (
                    <Link href="/forgot-password" className="link">
                        <AppIcon name="send" />
                        {t('password.send_link')}
                    </Link>
                )}
                <ErrorText>{form.errors.link ?? form.errors.token}</ErrorText>
                <PasswordField
                    label={t('field.new_password')}
                    name="password"
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={form.data.email}
                    // The handle is not told to whoever holds a link.
                    loginPartly
                    checking={form.processing}
                    value={form.data.password}
                    onChange={(value) => {
                        form.setData('password', value);
                        form.clearErrors('password', 'password_confirmation');
                    }}
                    error={form.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    autoComplete="new-password"
                    required
                    repeats={form.data.password}
                    limit={passwordPolicy?.maxLength}
                    value={form.data.password_confirmation}
                    onChange={(value) => {
                        form.setData('password_confirmation', value);
                        form.clearErrors('password_confirmation');
                    }}
                    error={form.errors.password_confirmation}
                />
                <Button icon="key" busy={form.processing} disabled={form.data.token === ''} className="w-full">
                    {t('password.reset_submit')}
                </Button>
            </Form>
        </>
    );
}

ResetPassword.layout = inGuest((_, t) => ({ title: t('password.reset_title'), variant: 'focused' }));
