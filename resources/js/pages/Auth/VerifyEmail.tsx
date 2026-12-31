import { Link, router } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { VerificationResend, type Contact } from '../../components/VerificationResend';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useQuietPoll } from '../../lib/poll';
import { inGuest } from '../../layouts/frames';

export interface Verification extends Contact {
    state: 'waiting' | 'expired' | 'confirmed';
    verifiedAt?: string;
    next?: string;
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

export default function VerifyEmail({ verification, corrected }: { verification: Verification; corrected?: boolean }) {
    const t = useT();
    const { state, email, delivery, deadline, verifiedAt, next } = verification;
    const screen = screens[state];
    const unconfirmed = state !== 'confirmed';
    const address = useRef<HTMLParagraphElement>(null);

    // Notices a confirmation made in another tab or on another device.
    useQuietPoll(POLL_MS, { only: ['verification', 'user'] }, unconfirmed);

    // After a correction the eye is led to the new address.
    useEffect(() => {
        if (corrected) address.current?.focus();
    }, [corrected]);

    return (
        <>
            <div className="text-center">
                <AppIcon name={screen.icon} size="lg" className="mx-auto block" />
                <h1 className="title-page mt-2">{t(screen.title)}</h1>
            </div>
            <p ref={address} tabIndex={-1} className="muted break-words">
                {t(screen.text, { email })}
            </p>
            {!unconfirmed && verifiedAt && (
                <p className="muted">
                    <When text="verify.confirmed_at" at={verifiedAt} time />
                </p>
            )}

            {unconfirmed && (delivery === 'refused' || delivery === 'failed') && (
                <ErrorText>{t('verify.failed')}</ErrorText>
            )}
            {state === 'waiting' && <p className="muted">{t('verify.check_spam')}</p>}
            {unconfirmed && deadline && (
                <p className="muted">
                    <When text="verify.finish_by" at={deadline} time />
                </p>
            )}

            {unconfirmed && <VerificationResend contact={verification} />}
            {!unconfirmed && (
                <Link href={next ?? '/'} className={`${buttonClass('primary')} w-full`}>
                    {t(next === '/onboarding' ? 'verify.to_questionnaire' : 'verify.continue')}
                </Link>
            )}

            {unconfirmed && (
                <div className="flex flex-wrap justify-between gap-2">
                    <Link href="/email/address" className="link">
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
