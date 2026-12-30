/**
 * Keeping what is on screen up to date by itself. A tab that is not looked at asks nothing, and
 * one left alone stops asking, so that it does not keep a forgotten session alive.
 */
import type { ReloadOptions } from '@inertiajs/core';
import { usePoll } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { expired, SIGNED_IN } from './expired';

/**
 * Marks a request that only refreshes what is on screen, by itself. It shows no progress and
 * ends no other visit's placeholder.
 */
export const BACKGROUND = { 'X-Background': '1' };

/** After this long without a key, a pointer or a scroll nobody is taken to be there. */
export const IDLE_MS = 10 * 60_000;

const SIGNS_OF_LIFE = ['pointerdown', 'pointermove', 'keydown', 'scroll', 'focus'] as const;

function useIdle() {
    const [idle, setIdle] = useState(false);
    useEffect(() => {
        let timer: number | undefined;
        const awake = () => {
            window.clearTimeout(timer);
            setIdle(false);
            timer = window.setTimeout(() => setIdle(true), IDLE_MS);
        };
        for (const sign of SIGNS_OF_LIFE) window.addEventListener(sign, awake, { passive: true });
        awake();

        return () => {
            window.clearTimeout(timer);
            for (const sign of SIGNS_OF_LIFE) window.removeEventListener(sign, awake);
        };
    }, []);

    return idle;
}

/**
 * Asks for some props of the page again every so often, while `active`. A missed answer is made
 * up by the next one without a word; a session that ended says so once and stops the asking.
 */
export function useQuietPoll(interval: number, options: ReloadOptions, active = true) {
    const idle = useIdle();
    const [lost, setLost] = useState(false);
    const { start, stop } = usePoll(
        interval,
        {
            ...options,
            headers: { ...BACKGROUND, [SIGNED_IN]: '1' },
            preserveErrors: true,
            onHttpException: (response) => {
                if (expired(response.headers)) setLost(true);

                return false;
            },
            onNetworkError: () => false,
        },
        { autoStart: false, background: 'pause', mode: 'rest' },
    );
    useEffect(() => {
        if (!active || idle || lost) return;
        start();

        return stop;
    }, [active, idle, lost, start, stop]);
}

/** The same rhythm for a request of one's own: `run` every so often, never two at a time. */
export function useEvery(interval: number, run: () => Promise<unknown>) {
    const idle = useIdle();
    const current = useRef(run);
    current.current = run;
    useEffect(() => {
        if (idle) return;
        let timer: number | undefined;
        let stopped = false;
        const later = () => {
            window.clearTimeout(timer);
            timer = window.setTimeout(async () => {
                if (document.visibilityState === 'visible') await current.current().catch(() => {});
                if (!stopped) later();
            }, interval);
        };
        later();

        return () => {
            stopped = true;
            window.clearTimeout(timer);
        };
    }, [interval, idle]);
}
