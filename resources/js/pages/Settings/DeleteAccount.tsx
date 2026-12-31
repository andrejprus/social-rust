import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { ConfirmDialog } from '../../components/Dialog';
import { Form } from '../../components/Form';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';
import { useHydrated } from '../../lib/hydrated';

export default function DeleteAccount() {
    const t = useT();
    const hydrated = useHydrated();
    const form = useForm({ password: '' });
    const [asking, setAsking] = useState(false);

    return (
        <>
            <section className="card-body form-stack">
                <Form
                    title={t('settings.delete_account')}
                    action="/settings/account"
                    intro={<p className="muted">{t('settings.delete_account_text')}</p>}
                    onSubmit={() => {
                        setAsking(true);
                    }}
                >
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
                    <Button icon="delete" variant="danger" busy={form.processing} disabled={!hydrated}>
                        {t('settings.delete_forever')}
                    </Button>
                </Form>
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
                            onError: () => clearSecrets(form, 'password'),
                            onFinish: () => setAsking(false),
                        })
                    }
                />
            </section>
        </>
    );
}

DeleteAccount.layout = inSettings((_, t) => t('settings.delete_account'));
