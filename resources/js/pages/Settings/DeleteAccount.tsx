import { useForm } from '@inertiajs/react';

import { Button, Card, Field, mutedClass } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function DeleteAccount() {
    const t = useT();
    const form = useForm({ password: '' });

    return (
        <SettingsLayout title={t('settings.delete_account')}>
            <Card>
                <h2 className="mb-1 font-semibold">{t('settings.delete_account')}</h2>
                <p className={`mb-3 ${mutedClass}`}>{t('settings.delete_account_text')}</p>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.delete('/settings/account', { onError: () => form.reset() });
                    }}
                    className="space-y-3"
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
            </Card>
        </SettingsLayout>
    );
}
