import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { ConfirmDialog } from '../../components/Dialog';
import { Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function DeleteAccount() {
    const t = useT();
    const form = useForm({ password: '' });
    const [asking, setAsking] = useState(false);

    return (
        <SettingsLayout title={t('settings.delete_account')}>
            <section className="card-body">
                <h2 className="font-semibold">{t('settings.delete_account')}</h2>
                <p className="muted mb-3">{t('settings.delete_account_text')}</p>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        setAsking(true);
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('field.password')}
                        name="password"
                        icon="password"
                        type="password"
                        autoComplete="current-password"
                        required
                        value={form.data.password}
                        onChange={(event) => form.setData('password', event.target.value)}
                        error={form.errors.password}
                    />
                    <Button icon="delete" variant="danger" disabled={form.processing}>
                        {t('settings.delete_forever')}
                    </Button>
                </form>
                <ConfirmDialog
                    open={asking}
                    title={t('confirm.delete_account_title')}
                    text={t('settings.delete_account_text')}
                    confirmLabel={t('settings.delete_forever')}
                    icon="delete"
                    busy={form.processing}
                    onClose={() => setAsking(false)}
                    onConfirm={() =>
                        form.delete('/settings/account', {
                            onError: () => form.reset(),
                            onFinish: () => setAsking(false),
                        })
                    }
                />
            </section>
        </SettingsLayout>
    );
}
