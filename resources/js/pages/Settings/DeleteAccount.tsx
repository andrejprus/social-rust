import { useForm } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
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
                        form.delete('/settings/account', { onError: () => form.reset() });
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('field.password')}
                        name="password"
                        type="password"
                        autoComplete="current-password"
                        required
                        value={form.data.password}
                        onChange={(event) => form.setData('password', event.target.value)}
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
