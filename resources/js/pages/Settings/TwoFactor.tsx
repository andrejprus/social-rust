import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { ConfirmDialog } from '../../components/Dialog';
import { Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';

interface Props {
    setup: { qrCode: string; key: string } | null;
    recoveryCodes: string[] | null;
}

export default function TwoFactor({ setup, recoveryCodes }: Props) {
    const t = useT();
    const user = usePage().props.user!;
    const form = useForm({ code: '' });
    const [showCodes, setShowCodes] = useState(false);
    const [disabling, setDisabling] = useState(false);
    const action = useAction<'enable' | 'cancel' | 'codes' | 'disable'>();
    const options = { preserveScroll: true };

    return (
        <SettingsLayout title={t('settings.two_factor')}>
            <section className="card-body space-y-3">
                <h2 className="font-semibold">{t('settings.two_factor')}</h2>
                <p className="muted">{user.twoFactor ? t('two_factor.on') : t('two_factor.off')}</p>

                {!user.twoFactor && !setup && (
                    <Button
                        type="button"
                        icon="shield"
                        busy={action.running === 'enable'}
                        onClick={() => router.post('/settings/two-factor', {}, action.track('enable', options))}
                    >
                        {t('two_factor.enable')}
                    </Button>
                )}

                {!user.twoFactor && setup && (
                    <>
                        <p className="text-sm">{t('two_factor.scan')}</p>
                        <img
                            src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(setup.qrCode)}`}
                            alt={t('two_factor.qr_alt')}
                            className="qr"
                        />
                        <p className="text-sm">
                            {t('two_factor.manual_key')} <code className="break-all select-all">{setup.key}</code>
                        </p>
                        <form
                            noValidate
                            onSubmit={(event) => {
                                event.preventDefault();
                                form.post('/settings/two-factor/confirm', {
                                    ...options,
                                    onSuccess: () => setShowCodes(true),
                                });
                            }}
                            className="form-stack"
                        >
                            <Field
                                label={t('field.code')}
                                name="code"
                                icon="code"
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                required
                                value={form.data.code}
                                onChange={(event) => form.setData('code', event.target.value)}
                                error={form.errors.code}
                            />
                            <div className="flex gap-2">
                                <Button icon="check" busy={form.processing}>
                                    {t('common.confirm')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    busy={action.running === 'cancel'}
                                    onClick={() =>
                                        router.delete('/settings/two-factor', action.track('cancel', options))
                                    }
                                >
                                    {t('common.cancel')}
                                </Button>
                            </div>
                        </form>
                    </>
                )}

                {user.twoFactor && (
                    <>
                        {showCodes && recoveryCodes && (
                            <>
                                <p className="text-sm">{t('two_factor.codes_hint')}</p>
                                <ul className="codes">
                                    {recoveryCodes.map((code) => (
                                        <li key={code}>{code}</li>
                                    ))}
                                </ul>
                            </>
                        )}
                        <div className="flex flex-wrap gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                icon="key"
                                onClick={() => setShowCodes(!showCodes)}
                            >
                                {showCodes ? t('two_factor.hide_codes') : t('two_factor.show_codes')}
                            </Button>
                            <Button
                                type="button"
                                variant="secondary"
                                icon="refresh"
                                busy={action.running === 'codes'}
                                onClick={() =>
                                    router.post(
                                        '/settings/two-factor/recovery-codes',
                                        {},
                                        action.track('codes', options),
                                    )
                                }
                            >
                                {t('two_factor.regenerate')}
                            </Button>
                            <Button type="button" variant="danger" icon="delete" onClick={() => setDisabling(true)}>
                                {t('two_factor.disable')}
                            </Button>
                        </div>
                        <ConfirmDialog
                            open={disabling}
                            title={t('confirm.two_factor_title')}
                            text={t('confirm.two_factor_text')}
                            confirmLabel={t('two_factor.disable')}
                            icon="delete"
                            busy={action.running === 'disable'}
                            onClose={() => setDisabling(false)}
                            onConfirm={() =>
                                router.delete(
                                    '/settings/two-factor',
                                    action.track('disable', { ...options, onFinish: () => setDisabling(false) }),
                                )
                            }
                        />
                    </>
                )}
            </section>
        </SettingsLayout>
    );
}
