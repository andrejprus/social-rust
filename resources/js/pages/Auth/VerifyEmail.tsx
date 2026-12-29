import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export interface Verification {
    state: 'waiting' | 'expired' | 'confirmed' | 'preview' | 'invalid' | 'mismatch';
    email: string;
    resendIn: number;
    failed: boolean;
    token?: string;
    link?: string;
}

export const POLL_MS = 5000;

const screens: Record<Verification['state'], { icon: IconName; title: Key; text: Key }> = {
    waiting: { icon: 'mail-check', title: 'verify.title', text: 'verify.text' },
    preview: { icon: 'mail-check', title: 'verify.title', text: 'verify.preview_text' },
    expired: { icon: 'joined', title: 'verify.expired_title', text: 'verify.expired_text' },
    confirmed: { icon: 'success', title: 'verify.confirmed_title', text: 'verify.confirmed_text' },
    invalid: { icon: 'error', title: 'verify.invalid_title', text: 'verify.invalid_text' },
    mismatch: { icon: 'error', title: 'verify.mismatch_title', text: 'verify.mismatch_text' },
};

/** Notices a confirmation made in another tab or on another device. */
function useConfirmationWatch(active: boolean) {
    useEffect(() => {
        if (!active) return;

        const check = () => {
            if (document.visibilityState === 'visible') router.reload({ only: ['verification', 'user'] });
        };
        const timer = window.setInterval(check, POLL_MS);
        document.addEventListener('visibilitychange', check);

        return () => {
            window.clearInterval(timer);
            document.removeEventListener('visibilitychange', check);
        };
    }, [active]);
}

function LogoutButton() {
    const t = useT();
    const action = useAction();

    return (
        <Button
            type="button"
            variant="link"
            icon="logout"
            busy={action.running !== null}
            onClick={() => router.post('/logout', {}, action.track('logout'))}
        >
            {t('auth.logout')}
        </Button>
    );
}

function Resend({ wait }: { wait: number }) {
    const t = useT();
    const form = useForm({});
    const [seconds, setSeconds] = useState(wait);

    useEffect(() => setSeconds(wait), [wait]);
    useEffect(() => {
        if (seconds <= 0) return;
        const timer = window.setTimeout(() => setSeconds(seconds - 1), 1000);

        return () => window.clearTimeout(timer);
    }, [seconds]);
    const submit = () => form.post('/email/resend');

    return (
        <div>
            <Button
                type="button"
                onClick={submit}
                icon="send"
                busy={form.processing}
                disabled={seconds > 0}
                className="w-full"
            >
                {seconds > 0 ? t('verify.resend_in', { seconds }) : t('verify.resend')}
            </Button>
        </div>
    );
}

function Confirm({ token }: { token: string }) {
    const t = useT();
    const form = useForm({ token });
    const submit = () => form.post('/email/confirm');

    return (
        <div>
            <Button type="button" onClick={submit} icon="check" busy={form.processing} className="w-full">
                {t('verify.confirm')}
            </Button>
            <ErrorText>{form.errors.token}</ErrorText>
        </div>
    );
}

export default function VerifyEmail({ verification }: { verification: Verification }) {
    const t = useT();
    const { state, email, resendIn, failed, token, link } = verification;
    const screen = screens[state];
    const unconfirmed = state === 'waiting' || state === 'expired';

    useConfirmationWatch(unconfirmed);

    // Signing out first makes the link ask for a login and then open for its owner.
    const action = useAction();
    const switchAccount = () =>
        router.post('/logout', {}, action.track('switch', { onSuccess: () => router.visit(link!) }));

    return (
        <>
            <div className="text-center">
                <AppIcon name={screen.icon} size="lg" className="mx-auto block" />
                <h1 className="title-page mt-2">{t(screen.title)}</h1>
            </div>
            <p className="muted break-words">{t(screen.text, { email })}</p>

            {unconfirmed && failed && <ErrorText>{t('verify.failed')}</ErrorText>}
            {state === 'waiting' && <p className="muted">{t('verify.check_spam')}</p>}

            {state === 'preview' && <Confirm token={token!} />}
            {(unconfirmed || state === 'invalid') && <Resend wait={resendIn} />}
            {state === 'mismatch' && (
                <Button type="button" className="w-full" busy={action.running !== null} onClick={switchAccount}>
                    {t('verify.switch')}
                </Button>
            )}
            {(state === 'confirmed' || state === 'mismatch') && (
                <Link href="/" className={`${buttonClass(state === 'confirmed' ? 'primary' : 'secondary')} w-full`}>
                    {t('verify.continue')}
                </Link>
            )}

            {state !== 'confirmed' && (
                <div className="flex flex-wrap justify-between gap-2">
                    {state !== 'mismatch' && (
                        <Link href="/settings/security" className="link">
                            <AppIcon name="edit" />
                            {t('verify.change_email')}
                        </Link>
                    )}
                    <LogoutButton />
                </div>
            )}
        </>
    );
}

VerifyEmail.layout = inGuest<{ verification: Verification }>(({ verification }, t) => ({
    title: t(screens[verification.state].title),
    variant: 'focused',
}));
