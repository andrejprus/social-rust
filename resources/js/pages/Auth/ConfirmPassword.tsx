import { Link, useForm } from '@inertiajs/react';

import { Form } from '../../components/Form';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

interface Props {
    needsCode?: boolean;
    /** The same question, asked to store the password in a newer form; it may be put off. */
    renewal?: boolean;
}

export default function ConfirmPassword({ needsCode = false, renewal = false }: Props) {
    const t = useT();
    const form = useForm({ password: '', code: '' });
    const url = renewal ? '/settings/password/renewal' : '/confirm-password';

    return (
        <>
            <Form
                title={t(renewal ? 'password.renewal_title' : 'confirm.title')}
                level={1}
                action={url}
                intro={<p className="muted">{t(renewal ? 'password.renewal_text' : 'confirm.text')}</p>}
                onSubmit={() => {
                    form.post(url, {
                        onFinish: () => clearSecrets(form, 'password', 'code'),
                    });
                }}
            >
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="current-password"
                    required
                    autoFocus
                    value={form.data.password}
                    onChange={(value) => {
                        form.setData('password', value);
                        form.clearErrors('password');
                    }}
                    error={form.errors.password}
                />
                {needsCode && (
                    <Field
                        label={t('field.code')}
                        name="code"
                        icon="shield"
                        autoComplete="one-time-code"
                        required
                        value={form.data.code}
                        onChange={(event) => form.setData('code', event.target.value)}
                        error={form.errors.code}
                    />
                )}
                <Button icon="check" busy={form.processing} className="w-full">
                    {t('common.confirm')}
                </Button>
            </Form>
            <p className="text-center">
                {renewal ? (
                    <Link href="/settings/password/renewal" method="delete" as="button" className="link">
                        <AppIcon name="clear" />
                        {t('password.renewal_skip')}
                    </Link>
                ) : (
                    <Link href="/" className="link">
                        <AppIcon name="clear" />
                        {t('common.cancel')}
                    </Link>
                )}
            </p>
        </>
    );
}

ConfirmPassword.layout = inGuest<Props>(({ renewal }, t) => ({
    title: t(renewal ? 'password.renewal_title' : 'confirm.title'),
    variant: 'focused',
}));
