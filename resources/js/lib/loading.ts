import { useEffect, useState } from 'react';

/** Quick work shows nothing; what is shown stays long enough not to flicker. */
/** How the last visit was made. Only asking for a page again repeats nothing. */
export const lastVisit = { method: 'get' };

export const DELAY_MS = 150;
export const MINIMUM_MS = 400;

export function createLatch(changed: (shown: boolean) => void) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let since: number | null = null;
    const show = (shown: boolean) => {
        since = shown ? Date.now() : null;
        changed(shown);
    };

    return (busy: boolean) => {
        clearTimeout(timer);
        if (busy && since === null) timer = setTimeout(() => show(true), DELAY_MS);
        if (!busy && since !== null) {
            timer = setTimeout(() => show(false), Math.max(0, MINIMUM_MS - (Date.now() - since)));
        }
    };
}

/** `busy` as it should be shown on screen. */
export function useLatched(busy: boolean) {
    const [shown, setShown] = useState(false);
    const [latch] = useState(() => createLatch(setShown));
    useEffect(() => {
        latch(busy);
    }, [busy, latch]);

    return shown;
}

export type Shape = 'form' | 'list' | 'post' | 'profile' | 'thread' | 'codes' | 'chip' | 'mark';

/** The layout of the page at `path`, for the placeholder shown while it loads. */
export function shapeOf(path: string): Shape {
    if (/^\/(u|profiles)\//.test(path)) return 'profile';
    if (path === '/posts/create' || /^\/posts\/[^/]+\/(edit|audience|versions|compare)$/.test(path)) return 'form';
    if (path === '/posts/mentions' || path === '/posts/scheduled' || path === '/posts/coauthoring') return 'list';
    if (/^\/(posts|comments)(\/|$)/.test(path)) return 'post';
    if (
        path === '/settings/blocks' ||
        path === '/feed/sources' ||
        path === '/feed/history' ||
        /^\/feed\/(sets|shared)(\/|$)/.test(path) ||
        /^\/(friends|circles|following|starter-sets)(\/|$)/.test(path)
    )
        return 'list';
    if (/^\/(settings|confirm-password|email|onboarding|login|register|forgot-password|reset-password)/.test(path)) {
        return 'form';
    }
    if (/^\/[a-z-]+$/.test(path)) return 'list';

    return 'form';
}

let destination: Shape = 'form';
let current: Shape | null = null;
const listeners = new Set<() => void>();
const latch = createLatch((shown) => {
    current = shown ? destination : null;
    for (const listener of listeners) listener();
});

export const pageLoading = {
    start(path: string) {
        destination = shapeOf(path);
        latch(true);
    },
    finish: () => latch(false),
    subscribe: (listener: () => void) => {
        listeners.add(listener);
        return () => void listeners.delete(listener);
    },
    read: () => current,
    server: () => null,
};
