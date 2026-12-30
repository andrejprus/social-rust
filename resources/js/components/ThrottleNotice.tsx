import { useEffect, useState, useSyncExternalStore } from 'react';

import { useT } from '../lib/i18n';
import { throttle, type Refusal } from '../lib/throttle';
import { AppIcon } from './AppIcon';

/** Under the form that was refused for being sent too often: that it was, and how long to wait. */
export function ThrottleNotice({ id }: { id: string }) {
    const refusal = useSyncExternalStore(throttle.subscribe, throttle.read, throttle.server);

    return refusal?.form === id ? <Countdown key={refusal.until} refusal={refusal} /> : null;
}

const left = (until: number) => Math.max(0, Math.ceil((until - Date.now()) / 1000));

function Countdown({ refusal }: { refusal: Refusal }) {
    const t = useT();
    const [seconds, setSeconds] = useState(() => left(refusal.until));

    useEffect(() => {
        const timer = window.setInterval(() => setSeconds(left(refusal.until)), 1000);

        return () => window.clearInterval(timer);
    }, [refusal.until]);

    return (
        <div>
            {/* Announced once; the running count below it is not. */}
            <p role="alert" className="field-error">
                <AppIcon name="error" />
                {t('error.throttled')}
            </p>
            {seconds > 0 ? (
                <p className="muted">{t('error.throttled_wait', { seconds })}</p>
            ) : (
                <p role="status" className="muted">
                    {t('error.throttled_over')}
                </p>
            )}
        </div>
    );
}
