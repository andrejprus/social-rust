import { Link, router } from '@inertiajs/react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { VerificationResend } from '../../components/VerificationResend';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useQuietPoll } from '../../lib/poll';
import { inGuest } from '../../layouts/frames';

export interface Verification {
    state: 'waiting' | 'expired' | 'confirmed';
    email: string;
    resendIn: number;
    failed: boolean;
}

export const POLL_MS = 5000;

const screens: Record<Verification['state'], { icon: IconName; title: Key; text: Key }> = {
    waiting: { icon: 'mail-check', title: 'verify.title', text: 'verify.text' },
    expired: { icon: 'joined', title: 'verify.expired_title', text: 'verify.expired_text' },
    confirmed: { icon: 'success', title: 'verify.confirmed_title', text: 'verify.confirmed_text' },
};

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

export default function VerifyEmail({ verification }: { verification: Verification }) {
    const t = useT();
    const { state, email, resendIn, failed } = verification;
    const screen = screens[state];
    const unconfirmed = state !== 'confirmed';

    // Notices a confirmation made in another tab or on another device.
    useQuietPoll(POLL_MS, { only: ['verification', 'user'] }, unconfirmed);

    return (
        <>
            <div className="text-center">
                <AppIcon name={screen.icon} size="lg" className="mx-auto block" />
                <h1 className="title-page mt-2">{t(screen.title)}</h1>
            </div>
            <p className="muted break-words">{t(screen.text, { email })}</p>

            {unconfirmed && failed && <ErrorText>{t('verify.failed')}</ErrorText>}
            {state === 'waiting' && <p className="muted">{t('verify.check_spam')}</p>}

            {unconfirmed && <VerificationResend wait={resendIn} />}
            {!unconfirmed && (
                <Link href="/" className={`${buttonClass('primary')} w-full`}>
                    {t('verify.continue')}
                </Link>
            )}

            {unconfirmed && (
                <div className="flex flex-wrap justify-between gap-2">
                    <Link href="/settings/security" className="link">
                        <AppIcon name="edit" />
                        {t('verify.change_email')}
                    </Link>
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
