import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { Form } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { Button, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';

interface Props {
    setup: { qrCode: string; key: string } | null;
    /** Sent only when asked for. */
    recoveryCodes?: string[] | null;
}

/** The codes, with ways to keep them that stay on this device. */
function RecoveryCodes({ codes }: { codes: string[] }) {
    const t = useT();
    const [result, setResult] = useState<'two_factor.codes_copied' | 'two_factor.codes_copy_failed' | null>(null);
    const text = `${codes.join('\n')}\n`;

    const copy = () =>
        Promise.resolve()
            .then(() => navigator.clipboard.writeText(text))
            .then(
                () => setResult('two_factor.codes_copied'),
                () => setResult('two_factor.codes_copy_failed'),
            );
    const download = () => {
        const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
        const link = document.createElement('a');
        link.href = url;
        link.download = 'recovery-codes.txt';
        link.click();
        URL.revokeObjectURL(url);
    };

    return (
        <>
            <p className="text-sm">{t('two_factor.codes_hint')}</p>
            <ul className="codes">
                {codes.map((code) => (
                    <li key={code}>{code}</li>
                ))}
            </ul>
            <div className="flex flex-wrap gap-2">
                <Button type="button" variant="secondary" icon="copy" onClick={copy}>
                    {t('two_factor.codes_copy')}
                </Button>
                <Button type="button" variant="secondary" icon="download" onClick={download}>
                    {t('two_factor.codes_download')}
                </Button>
            </div>
            <p role="status" className="muted">
                {result && t(result)}
            </p>
        </>
    );
}

export default function TwoFactor({ setup, recoveryCodes }: Props) {
    const t = useT();
    const user = usePage().props.user!;
    const form = useForm({ code: '' });
    const [showCodes, setShowCodes] = useState(false);
    const [disabling, setDisabling] = useState(false);
    const action = useAction<'enable' | 'cancel' | 'codes' | 'disable'>();
    const options = { preserveScroll: true };
    const [loading, setLoading] = useState(false);

    const load = () => {
        setShowCodes(true);
        router.reload({
            only: ['recoveryCodes'],
            onStart: () => setLoading(true),
            onFinish: () => setLoading(false),
        });
    };
    const hide = () => {
        setShowCodes(false);
        // Taken off the page and out of its history entry.
        router.replaceProp('recoveryCodes', undefined);
    };

    return (
        <>
            <section className="card-body space-y-3">
                <h2 className="font-semibold">{t('settings.two_factor')}</h2>
                <p className="muted">{user.twoFactor ? t('two_factor.on') : t('two_factor.off')}</p>

                {!user.twoFactor && !user.verified && (
                    <>
                        <p className="text-sm">{t('two_factor.confirm_email')}</p>
                        <Link href="/email/verify" className="link">
                            <AppIcon name="mail-forward" />
                            {t('verify.title')}
                        </Link>
                    </>
                )}

                {!user.twoFactor && user.verified && !setup && (
                    <Button
                        type="button"
                        icon="shield"
                        busy={action.running === 'enable'}
                        onClick={() => router.post('/settings/two-factor', {}, action.track('enable', options))}
                    >
                        {t('two_factor.enable')}
                    </Button>
                )}

                {!user.twoFactor && user.verified && setup && (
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
                        <Form
                            title={t('two_factor.enter_code')}
                            level={3}
                            action="/settings/two-factor/confirm"
                            onSubmit={() => {
                                form.post('/settings/two-factor/confirm', {
                                    ...options,
                                    onSuccess: load,
                                });
                            }}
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
                        </Form>
                    </>
                )}

                {user.twoFactor && (
                    <>
                        {showCodes &&
                            (loading || action.running === 'codes' ? (
                                <Skeleton shape="codes" />
                            ) : recoveryCodes ? (
                                <RecoveryCodes codes={recoveryCodes} />
                            ) : (
                                <div role="alert" className="pending field-error">
                                    <AppIcon name="error" />
                                    <span>{t('two_factor.codes_failed')}</span>
                                    <Button type="button" variant="link" icon="refresh" onClick={load}>
                                        {t('state.retry')}
                                    </Button>
                                </div>
                            ))}
                        <div className="flex flex-wrap gap-2">
                            <Button type="button" variant="secondary" icon="key" onClick={showCodes ? hide : load}>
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
                                        // The answer carries no codes, so the open list asks for the new ones.
                                        action.track('codes', { ...options, onSuccess: () => showCodes && load() }),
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
        </>
    );
}

TwoFactor.layout = inSettings((_, t) => t('settings.two_factor'));
