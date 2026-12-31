import { Link, router, useForm } from '@inertiajs/react';
import { useEffect } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { VerificationResend, type Contact } from '../../components/VerificationResend';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useHydrated } from '../../lib/hydrated';
import { useT, type Key } from '../../lib/i18n';
import { announceVerification } from '../../lib/verificationSync';
import { inGuest } from '../../layouts/frames';

export interface LinkScreen {
    state:
        | 'login_required'
        | 'account_mismatch'
        | 'ready_to_confirm'
        | 'verified_now'
        | 'already_verified'
        | 'invalid_link'
        | 'expired_link'
        | 'context_expired'
        | 'revoked_link'
        | 'verification_unavailable'
        | 'registration_expired'
        | 'no_longer_valid';
    signedIn: boolean;
    flow?: string;
    /** The mask of the address, for its owner only. */
    email?: string;
    /** Who is signed in, on a mismatch. */
    actor?: number;
    /** The owner's unconfirmed address, and whether another email may be asked. */
    contact?: Contact;
    verifiedAt?: string;
    next?: string;
}

const screens: Record<LinkScreen['state'], { icon: IconName; title: Key; text: Key }> = {
    login_required: { icon: 'mail-check', title: 'verify.title', text: 'verify.sign_in_text' },
    account_mismatch: { icon: 'user-switch', title: 'verify.mismatch_title', text: 'verify.mismatch_text' },
    ready_to_confirm: { icon: 'mail-check', title: 'verify.title', text: 'verify.preview_text' },
    verified_now: { icon: 'success', title: 'verify.confirmed_title', text: 'verify.confirmed_text' },
    already_verified: { icon: 'success', title: 'verify.already_title', text: 'verify.already_text' },
    invalid_link: { icon: 'error', title: 'verify.invalid_title', text: 'verify.invalid_text' },
    expired_link: { icon: 'joined', title: 'verify.expired_title', text: 'verify.expired_text' },
    context_expired: { icon: 'joined', title: 'verify.context_title', text: 'verify.context_text' },
    revoked_link: { icon: 'error', title: 'verify.revoked_title', text: 'verify.revoked_text' },
    verification_unavailable: { icon: 'error', title: 'verify.unavailable_title', text: 'verify.unavailable_text' },
    registration_expired: { icon: 'joined', title: 'verify.closed_title', text: 'verify.closed_text' },
    no_longer_valid: { icon: 'error', title: 'verify.gone_title', text: 'verify.gone_text' },
};

/** The one action that confirms: a press of its owner, never the page opening. */
function Confirm({ flow }: { flow: string }) {
    const t = useT();
    const form = useForm({ flow });
    const hydrated = useHydrated();

    return (
        <Form
            title={t('verify.confirm')}
            level={2}
            action="/email/confirm"
            onSubmit={() => form.post('/email/confirm')}
        >
            <Button icon="check" busy={form.processing} disabled={!hydrated} className="w-full">
                {t('verify.confirm')}
            </Button>
            <ErrorText>{form.errors.flow}</ErrorText>
        </Form>
    );
}

function Cancel({ flow, label }: { flow: string; label: Key }) {
    const t = useT();
    const action = useAction();

    return (
        <Button
            type="button"
            variant="secondary"
            icon="clear"
            className="w-full"
            busy={action.running !== null}
            onClick={() => router.post('/email/verify/cancel', { flow }, action.track('cancel'))}
        >
            {t(label)}
        </Button>
    );
}

function SignIn({ flow }: { flow: string }) {
    const t = useT();
    const action = useAction();

    return (
        <Button
            type="button"
            icon="login"
            className="w-full"
            busy={action.running !== null}
            onClick={() => router.post('/email/verify/sign-in', { flow }, action.track('sign-in'))}
        >
            {t('auth.login')}
        </Button>
    );
}

function Switch({ flow, actor }: { flow: string; actor: number }) {
    const t = useT();
    const action = useAction();

    return (
        <Button
            type="button"
            icon="user-switch"
            className="w-full"
            busy={action.running !== null}
            onClick={() => router.post('/email/switch-account', { flow, actor }, action.track('switch'))}
        >
            {t('verify.switch')}
        </Button>
    );
}

export default function VerifyLink({ link }: { link: LinkScreen }) {
    const t = useT();
    const { state, signedIn, flow, email, actor, contact, verifiedAt, next } = link;
    // With no flow left there is nothing to try again with: only the link in the email.
    const screen =
        state === 'verification_unavailable' && !flow
            ? { ...screens[state], text: 'verify.unavailable_reopen' as const }
            : screens[state];
    const done = state === 'verified_now' || state === 'already_verified';

    useEffect(() => {
        if (done) announceVerification();
    }, [done]);

    // A page brought back from the browser's memory asks again who is looking and what holds.
    useEffect(() => {
        const again = (event: PageTransitionEvent) => event.persisted && router.reload();
        window.addEventListener('pageshow', again);

        return () => window.removeEventListener('pageshow', again);
    }, []);

    return (
        <>
            <div className="text-center">
                <AppIcon name={screen.icon} size="lg" className="mx-auto block" />
                <h1 className="title-page mt-2">{t(screen.title)}</h1>
            </div>
            <p className="muted break-words" role="status">
                {t(screen.text, { email: email ?? '' })}
            </p>
            {done && verifiedAt && (
                <p className="muted">
                    <When text="verify.confirmed_at" at={verifiedAt} time />
                </p>
            )}

            {state === 'ready_to_confirm' && flow && <Confirm flow={flow} />}
            {(state === 'login_required' || (state === 'expired_link' && !signedIn)) && flow && <SignIn flow={flow} />}
            {state === 'login_required' && flow && <Cancel flow={flow} label="common.cancel" />}
            {state === 'account_mismatch' && flow && actor !== undefined && (
                <>
                    <Switch flow={flow} actor={actor} />
                    <Cancel flow={flow} label="verify.stay" />
                </>
            )}
            {contact && !done && state !== 'ready_to_confirm' && state !== 'registration_expired' && (
                <VerificationResend contact={contact} />
            )}
            {state === 'verification_unavailable' && flow && (
                <Button type="button" variant="secondary" icon="refresh" busy={false} onClick={() => router.reload()}>
                    {t('state.retry')}
                </Button>
            )}
            {done && (
                <Link href={next ?? '/'} className={`${buttonClass('primary')} w-full`}>
                    {t(next === '/onboarding' ? 'verify.to_questionnaire' : 'verify.continue')}
                </Link>
            )}
            {!done && signedIn && state !== 'account_mismatch' && (
                <Link href="/email/verify" className="link">
                    <AppIcon name="mail" />
                    {t('verify.back')}
                </Link>
            )}
        </>
    );
}

VerifyLink.layout = inGuest<{ link: LinkScreen }>(({ link }, t) => ({
    title: t(screens[link.state].title),
    variant: 'focused',
}));
