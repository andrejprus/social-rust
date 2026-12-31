import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';

export interface Pause {
    /** Tells one pause from the next, which may be just as long. */
    until: number;
    /** What was left of it when the page was made. */
    seconds: number;
}

/**
 * The seconds still to wait. Counted from the length of the pause on the browser's steady clock,
 * so that a wrong or changed time of day makes no difference; the server has the last word.
 */
export function usePause(pause: Pause | null | undefined): number {
    const [state, setState] = useState({ until: pause?.until, left: pause?.seconds ?? 0 });
    const until = pause?.until;
    const seconds = pause?.seconds ?? 0;

    useEffect(() => {
        if (until === undefined) return;
        const end = performance.now() + seconds * 1000;
        const tick = () => setState({ until, left: Math.max(0, Math.ceil((end - performance.now()) / 1000)) });
        const timer = window.setInterval(tick, 500);
        // A tab left in the background may not have been counting.
        document.addEventListener('visibilitychange', tick);

        return () => {
            window.clearInterval(timer);
            document.removeEventListener('visibilitychange', tick);
        };
    }, [until, seconds]);

    // Until the count of a new pause has started, its whole length is left.
    return state.until === until ? state.left : seconds;
}

/** That sending is paused and for how long, said once when it starts and once when it ends. */
export function LoginPause({ id, left }: { id: string; left: number }) {
    const t = useT();

    return (
        <div className="alert-warning">
            {left > 0 && (
                <>
                    <p role="alert" className="label-icon">
                        <AppIcon name="clock" />
                        {t('auth.login_paused')}
                    </p>
                    {/* Read when asked for: a number that changes every second is not announced. */}
                    <p id={id} className="muted">
                        {t('auth.throttled', { seconds: left })}
                    </p>
                </>
            )}
            <p role="status">{left > 0 ? '' : t('auth.login_resumed')}</p>
        </div>
    );
}
