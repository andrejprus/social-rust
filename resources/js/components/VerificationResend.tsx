import { useForm } from '@inertiajs/react';
import { useEffect, useId, useState } from 'react';

import { useT } from '../lib/i18n';
import { throttle } from '../lib/throttle';
import { ThrottleNotice } from './ThrottleNotice';
import { Button } from './ui';

/** Asks for a new confirmation email, once the pause since the last one has passed. */
export function VerificationResend({ wait }: { wait: number }) {
    const t = useT();
    const form = useForm({});
    const [seconds, setSeconds] = useState(wait);

    useEffect(() => setSeconds(wait), [wait]);
    useEffect(() => {
        if (seconds <= 0) return;
        const timer = window.setTimeout(() => setSeconds(seconds - 1), 1000);

        return () => window.clearTimeout(timer);
    }, [seconds]);
    const id = useId();
    const submit = () => {
        throttle.sending(id);
        form.post('/email/resend');
    };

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
            <ThrottleNotice id={id} />
        </div>
    );
}
