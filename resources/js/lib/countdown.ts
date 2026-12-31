import { useEffect, useState } from 'react';

const whole = (milliseconds: number) => Math.ceil(milliseconds / 1000);

/**
 * Whole seconds left of a wait the server stated as two of its own moments. Their difference is
 * counted down on the clock that only goes forward, so that a wrong or changed computer clock
 * moves nothing. One timer, stopped while the page is not looked at.
 */
export function useCountdown(serverNow: number, until?: number) {
    const total = until === undefined ? 0 : Math.max(0, until - serverNow);
    const [left, setLeft] = useState(() => whole(total));

    useEffect(() => {
        const received = performance.now();
        let timer: number | undefined;
        const tick = () => {
            window.clearTimeout(timer);
            const rest = Math.max(0, total - (performance.now() - received));
            setLeft(whole(rest));
            if (rest > 0 && document.visibilityState === 'visible') {
                timer = window.setTimeout(tick, rest % 1000 || 1000);
            }
        };
        tick();
        document.addEventListener('visibilitychange', tick);

        return () => {
            window.clearTimeout(timer);
            document.removeEventListener('visibilitychange', tick);
        };
    }, [serverNow, total]);

    return left;
}
