/**
 * Telling the server what was on the screen and how far it was read, for the statistics of
 * the author. Each view gets its own id, kept over retries, so it counts once.
 */
import { router } from '@inertiajs/react';

import { sendJson } from './send';

export type Source =
    | 'feed'
    | 'topic'
    | 'wall'
    | 'direct'
    | 'link'
    | 'embed'
    | 'notification'
    | 'search'
    | 'external'
    | 'reader';
export type ViewKind = 'view' | 'open' | 'link';

export interface Seen {
    id: string;
    post: string;
    kind: ViewKind;
    source: Source;
    again?: boolean;
    after_end?: boolean;
}

const WAIT_MS = 2000;
const BATCH = 50;
/** A connection away for long does not fill the memory. */
const MOST_WAITING = 200;

/** An id nobody else will make; works without a secure context too. */
export function eventId(): string {
    const bytes = crypto.getRandomValues(new Uint8Array(16));

    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

/** The temporary link the page was opened by, if it was. */
export function shareToken(): string | undefined {
    return /^\/posts\/shared\/([^/]+)/.exec(window.location.pathname)?.[1];
}

let waiting: Seen[] = [];
let timer: number | undefined;
/** Kept from when the view happened: the page may be another by the time it is sent. */
let token: string | undefined;

function send() {
    window.clearTimeout(timer);
    timer = undefined;
    if (waiting.length === 0) return;
    const events = waiting.splice(0, BATCH);
    const retry = () => {
        waiting = [...events, ...waiting].slice(0, MOST_WAITING);
        timer ??= window.setTimeout(send, WAIT_MS * 5);
    };
    sendJson('POST', '/insights/events', { events, token }, true)
        .then(({ status }) => {
            // A refused batch stays refused; one the server could not take goes again.
            if (status === 419 || status === 429 || status >= 500) retry();
            else if (waiting.length > 0) timer ??= window.setTimeout(send, 0);
        })
        .catch(retry);
}

export function report(event: Omit<Seen, 'id'>) {
    token = shareToken() ?? token;
    waiting.push({ id: eventId(), ...event });
    timer ??= window.setTimeout(send, WAIT_MS);
}

export const flushViews = send;

/** The address of the screen that was left for the present one, within this visit of the site. */
let left: string | null = null;

if (typeof window !== 'undefined') {
    router.on('start', (event) => {
        const { url, method, prefetch } = event.detail.visit;
        if (method === 'get' && !prefetch && url.pathname !== window.location.pathname) left = window.location.pathname;
    });
    window.addEventListener('popstate', () => (left = null));
    window.addEventListener('pagehide', send);
}

function sourceOfPath(path: string): Source {
    if (path === '/feed') return 'feed';
    if (path.startsWith('/u/') || path.startsWith('/profile')) return 'wall';
    if (path.startsWith('/notifications')) return 'notification';
    if (path.startsWith('/search')) return 'search';

    return 'direct';
}

/** Where the person came from to the screen of one post. */
export function entrySource(): Source {
    if (shareToken()) return 'link';
    if (left !== null) return sourceOfPath(left);
    if (!document.referrer) return 'direct';
    const from = new URL(document.referrer);

    return from.origin === window.location.origin ? sourceOfPath(from.pathname) : 'external';
}
