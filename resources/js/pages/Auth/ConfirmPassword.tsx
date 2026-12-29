import { Link, useForm } from '@inertiajs/react';

import { Form } from '../../components/Form';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function ConfirmPassword() {
    const t = useT();
    const form = useForm({ password: '' });

    return (
        <>
            <Form
                title={t('confirm.title')}
                level={1}
                intro={<p className="muted">{t('confirm.text')}</p>}
                onSubmit={() => {
                    form.post('/confirm-password', { onFinish: () => clearSecrets(form, 'password') });
                }}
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
                <Button icon="check" busy={form.processing} className="w-full">
                    {t('common.confirm')}
                </Button>
            </Form>
            <p className="text-center">
                <Link href="/" className="link">
                    <AppIcon name="clear" />
                    {t('common.cancel')}
                </Link>
            </p>
        </>
    );
}

ConfirmPassword.layout = inGuest((_, t) => ({ title: t('confirm.title'), variant: 'focused' }));
