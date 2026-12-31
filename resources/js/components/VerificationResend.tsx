import { router, useForm } from '@inertiajs/react';
import { useEffect, useId, useRef, useState } from 'react';

import { useAttempt } from '../lib/attempt';
import { useCountdown } from '../lib/countdown';
import { useT } from '../lib/i18n';
import { throttle } from '../lib/throttle';
import { AppIcon } from './AppIcon';
import { ThrottleNotice } from './ThrottleNotice';
import { Button, ErrorText } from './ui';
import { When } from './When';

/** The address waiting to be confirmed, as the server describes it to its owner. */
export interface Contact {
    /** The mask of the address. */
    email: string;
    version: number;
    serverNow: number;
    availableAt?: number;
    resend: 'now' | 'later' | 'never' | 'blocked';
    delivery?: 'queued' | 'retrying' | 'sent' | 'refused' | 'failed' | 'unknown';
    /** By when the registration has to be confirmed. */
    deadline?: string;
}

/** Past this a count of seconds says little: the moment is named instead. */
const LONG_SECONDS = 120;

/** Asks for a new confirmation email, once the pause since the last one has passed. */
export function VerificationResend({ contact }: { contact: Contact }) {
    const t = useT();
    const form = useForm({});
    const attempt = useAttempt();
    const [lost, setLost] = useState(false);
    const left = useCountdown(contact.serverNow, contact.availableAt);
    const id = useId();

    // Another address is another intention.
    useEffect(() => {
        attempt.settle();
        setLost(false);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [contact.version]);

    // Said once, when a wait that was on screen is over.
    const waited = useRef(false);
    if (left > 0) waited.current = true;
    const free = contact.resend === 'now' || (contact.resend === 'later' && left === 0);

    const submit = () => {
        setLost(false);
        throttle.sending(id);
        form.transform(() => ({ attempt: attempt.take(), version: contact.version }));
        form.post('/email/resend', {
            preserveScroll: true,
            onSuccess: () => attempt.settle(),
            onError: () => attempt.settle(),
            onNetworkError: () => {
                setLost(true);

                return false;
            },
        });
    };

    if (contact.resend === 'never' || contact.resend === 'blocked') {
        return (
            <p className="muted">
                <AppIcon name="joined" />
                {t(contact.resend === 'never' ? 'verify.resend_never' : 'verify.resend_blocked')}
            </p>
        );
    }

    return (
        <div className="form-stack">
            <Button
                type="button"
                onClick={submit}
                icon="send"
                busy={form.processing}
                disabled={!free}
                className="w-full"
            >
                {left > 0 && left < LONG_SECONDS ? t('verify.resend_in', { seconds: left }) : t('verify.resend')}
            </Button>
            {!free && (
                <p className="muted">
                    <AppIcon name="joined" />
                    {t('verify.pause')}{' '}
                    {left >= LONG_SECONDS && contact.availableAt !== undefined && (
                        <When text="verify.resend_at" at={new Date(contact.availableAt).toISOString()} time />
                    )}
                </p>
            )}
            {/* Always there, so that what appears in it is read out. */}
            <p role="status" className="muted">
                {free && waited.current ? t('verify.resend_free') : ''}
            </p>
            {contact.resend === 'later' && contact.availableAt === undefined && (
                <Button type="button" variant="secondary" icon="refresh" busy={false} onClick={() => router.reload()}>
                    {t('state.retry')}
                </Button>
            )}
            {lost && <ErrorText>{t('verify.resend_lost')}</ErrorText>}
            <ThrottleNotice id={id} />
        </div>
    );
}
