import { useSyncExternalStore } from 'react';

import { BACKGROUND } from './poll';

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

/**
 * How a visit concerns the screen. Only a `page` visit leaves it for another; `inPage` asks for
 * the same page again or sends something; `async` fills or refreshes one block while the person
 * goes on; `silent` refreshes by itself, or ahead of time, and shows nothing.
 */
export type VisitKind = 'page' | 'inPage' | 'async' | 'silent';

export function visitKind(
    visit: {
        method: string;
        url: URL;
        only: string[];
        except: string[];
        async: boolean;
        prefetch: boolean;
        headers?: Record<string, unknown>;
    },
    path: string,
): VisitKind {
    const unasked = Object.keys(BACKGROUND).every((name) => visit.headers?.[name] !== undefined);
    if (unasked || visit.prefetch) return 'silent';
    if (visit.async) return 'async';
    const elsewhere = visit.url.pathname !== path;

    return visit.method === 'get' && elsewhere && !visit.only.length && !visit.except.length ? 'page' : 'inPage';
}

/** The progress line under the header: on while any request the person waits for is running. */
export function createProgress(shown: (on: boolean) => void, delay = 250) {
    let running = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;

    return {
        start: () => {
            if (running++ === 0) timer = setTimeout(() => shown(true), delay);
        },
        finish: () => {
            running = Math.max(0, running - 1);
            if (running > 0) return;
            clearTimeout(timer);
            shown(false);
        },
    };
}

/** The line at the top of the page, one for everything that asks for it. */
export const pageProgress = createProgress((on) => document.documentElement.classList.toggle('is-loading', on));
