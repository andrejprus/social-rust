import { useSyncExternalStore } from 'react';

/** After this long the person is told the page is slow and may give up. */
export const SLOW_MS = 6000;
/** After this long the visit is stopped: the answer is no longer wanted. */
export const TIMEOUT_MS = 30_000;

/**
 * Watches one page visit at a time. Only visits that ask for a page are watched; a change that
 * was sent is never stopped, since the server may already have done it.
 */
export function createWatchdog(slow: (waiting: boolean) => void, expire: () => void) {
    let warning: ReturnType<typeof setTimeout> | undefined;
    let limit: ReturnType<typeof setTimeout> | undefined;
    const finish = () => {
        clearTimeout(warning);
        clearTimeout(limit);
        slow(false);
    };

    return {
        start: () => {
            finish();
            warning = setTimeout(() => slow(true), SLOW_MS);
            limit = setTimeout(() => {
                finish();
                expire();
            }, TIMEOUT_MS);
        },
        finish,
    };
}

let waiting = false;
const listeners = new Set<() => void>();

export const slowVisit = {
    set: (next: boolean) => {
        if (next === waiting) return;
        waiting = next;
        for (const listener of listeners) listener();
    },
    subscribe: (listener: () => void) => {
        listeners.add(listener);
        return () => void listeners.delete(listener);
    },
};

/** Whether the current page visit is taking unusually long. */
export const useSlowVisit = () =>
    useSyncExternalStore(
        slowVisit.subscribe,
        () => waiting,
        () => false,
    );
