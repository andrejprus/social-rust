import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Button, Card, Field, mutedClass } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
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
    const options = { preserveScroll: true };

    return (
        <SettingsLayout title={t('settings.two_factor')}>
            <Card className="space-y-3 p-4">
                <h2 className="font-semibold">{t('settings.two_factor')}</h2>
                <p className={mutedClass}>{user.twoFactor ? t('two_factor.on') : t('two_factor.off')}</p>

                {!user.twoFactor && !setup && (
                    <Button type="button" onClick={() => router.post('/settings/two-factor', {}, options)}>
                        {t('two_factor.enable')}
                    </Button>
                )}

                {!user.twoFactor && setup && (
                    <>
                        <p className="text-sm">{t('two_factor.scan')}</p>
                        <img
                            src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(setup.qrCode)}`}
                            alt={t('two_factor.qr_alt')}
                            className="h-48 w-48 rounded-lg bg-white p-2"
                        />
                        <p className="text-sm">
                            {t('two_factor.manual_key')} <code className="break-all select-all">{setup.key}</code>
                        </p>
                        <form
                            onSubmit={(event) => {
                                event.preventDefault();
                                form.post('/settings/two-factor/confirm', {
                                    ...options,
                                    onSuccess: () => setShowCodes(true),
                                });
                            }}
                            className="space-y-3"
                        >
                            <Field
                                label={t('field.code')}
                                name="code"
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                required
                                value={form.data.code}
                                onChange={(event) => form.setData('code', event.target.value)}
                                error={form.errors.code}
                            />
                            <div className="flex gap-2">
                                <Button disabled={form.processing}>{t('common.confirm')}</Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    onClick={() => router.delete('/settings/two-factor', options)}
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
                                <ul className="grid gap-1 rounded-lg bg-zinc-100 p-3 font-mono text-sm sm:grid-cols-2 dark:bg-zinc-800">
                                    {recoveryCodes.map((code) => (
                                        <li key={code} className="break-all">
                                            {code}
                                        </li>
                                    ))}
                                </ul>
                            </>
                        )}
                        <div className="flex flex-wrap gap-2">
                            <Button type="button" variant="secondary" onClick={() => setShowCodes(!showCodes)}>
                                {showCodes ? t('two_factor.hide_codes') : t('two_factor.show_codes')}
                            </Button>
                            <Button
                                type="button"
                                variant="secondary"
                                onClick={() => router.post('/settings/two-factor/recovery-codes', {}, options)}
                            >
                                {t('two_factor.regenerate')}
                            </Button>
                            <Button
                                type="button"
                                variant="danger"
                                onClick={() => router.delete('/settings/two-factor', options)}
                            >
                                {t('two_factor.disable')}
                            </Button>
                        </div>
                    </>
                )}
            </Card>
        </SettingsLayout>
    );
}
