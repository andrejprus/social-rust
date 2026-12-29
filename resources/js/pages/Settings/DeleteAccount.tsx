import { useForm } from '@inertiajs/react';

import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function DeleteAccount() {
    const t = useT();
    const form = useForm({ password: '' });

    return (
        <SettingsLayout title={t('settings.delete_account')}>
            <section className="card-body">
                <h2 className="font-semibold">{t('settings.delete_account')}</h2>
                <p className="muted mb-3">{t('settings.delete_account_text')}</p>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.delete('/settings/account', { onError: () => clearSecrets(form, 'password') });
                    }}
                    className="form-stack"
                    noValidate
                >
                    <PasswordField
                        label={t('field.password')}
                        name="password"
                        autoComplete="current-password"
                        required
                        value={form.data.password}
                        onChange={(value) => form.setData('password', value)}
                        error={form.errors.password}
                    />
                    <Button variant="danger" disabled={form.processing}>
                        {t('settings.delete_forever')}
                    </Button>
                </form>
            </section>
        </SettingsLayout>
    );
}
