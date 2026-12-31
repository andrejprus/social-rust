/**
 * Keeping the waiting screen true to what happens in other tabs and on other devices. A signal
 * only says that something may have moved: what did is always asked of the server.
 */
import { router } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { expired, SIGNED_IN } from './expired';
import { BACKGROUND } from './poll';

const CHANNEL = 'email-verification';
const SIGNAL = { type: 'changed', version: 1 };
/** How often the server is asked while the wait is young, for a confirmation made elsewhere. */
export const ASK_EVERY_MS = 30_000;
/** After this long only a signal or the reader asks. */
export const ASK_FOR_MS = 5 * 60_000;

/** Tells the other tabs of this browser to ask again. It carries no news and proves nothing. */
export function announceVerification() {
    if (typeof BroadcastChannel === 'undefined') return;
    const channel = new BroadcastChannel(CHANNEL);
    channel.postMessage(SIGNAL);
    channel.close();
}

/**
 * Asks for the screen's data again on a signal, on coming back to the tab or to the network, and
 * now and then for a few minutes; one request at a time. `stale` says the last one did not get
 * through, so that what is on screen may be old.
 */
export function useVerificationSync(active: boolean) {
    const [stale, setStale] = useState(false);
    const [checking, setChecking] = useState(false);
    const flight = useRef({ on: false, again: false, over: false, failures: 0, notBefore: 0 });

    const run = useCallback(function ask() {
        const state = flight.current;
        if (state.over) return;
        if (state.on) {
            state.again = true;

            return;
        }
        state.on = true;
        const failed = (wait = 0) => {
            state.failures += 1;
            state.notBefore = performance.now() + Math.max(wait, ASK_EVERY_MS * 2 ** Math.min(state.failures, 4));
            setStale(true);
        };
        router.reload({
            // Nothing but the masked state: the shared account props carry the address in full.
            only: ['verification'],
            headers: { ...BACKGROUND, [SIGNED_IN]: '1' },
            preserveErrors: true,
            onSuccess: () => {
                state.failures = 0;
                state.notBefore = 0;
                setStale(false);
            },
            onHttpException: (response) => {
                if (expired(response.headers)) state.over = true;
                else failed(Number(response.headers['retry-after'] ?? 0) * 1000);

                return false;
            },
            onNetworkError: () => {
                failed();

                return false;
            },
            onFinish: () => {
                state.on = false;
                setChecking(false);
                if (state.again) {
                    state.again = false;
                    ask();
                }
            },
        });
    }, []);

    /** A check the reader asked for: the only one that shows on the button. */
    const check = useCallback(() => {
        if (flight.current.over) return;
        setChecking(true);
        run();
    }, [run]);

    useEffect(() => {
        if (!active) return;
        const visible = () => document.visibilityState === 'visible';
        const seen = () => {
            if (visible()) run();
        };
        const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(CHANNEL);
        channel?.addEventListener('message', seen);
        for (const event of ['focus', 'pageshow', 'online']) window.addEventListener(event, seen);
        document.addEventListener('visibilitychange', seen);

        const started = performance.now();
        let timer: number | undefined;
        const later = () => {
            timer = window.setTimeout(() => {
                if (visible() && performance.now() >= flight.current.notBefore) run();
                if (performance.now() - started < ASK_FOR_MS) later();
            }, ASK_EVERY_MS);
        };
        later();

        return () => {
            window.clearTimeout(timer);
            channel?.close();
            for (const event of ['focus', 'pageshow', 'online']) window.removeEventListener(event, seen);
            document.removeEventListener('visibilitychange', seen);
        };
    }, [active, run]);

    return { stale, checking, check };
}
