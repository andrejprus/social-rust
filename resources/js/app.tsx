import { createInertiaApp, router } from '@inertiajs/react';

import { expired, SIGNED_IN } from './lib/expired';
import { lastVisit, pageLoading } from './lib/loading';
import { throttle } from './lib/throttle';
import { toast } from './lib/toast';
import { createTabSync } from './lib/session';
import { guardRemember } from './lib/remember';
import { pageProgress, createWatchdog, slowVisit, visitKind } from './lib/visits';

// The same value on the server and in the browser, so rendering matches.
const appName = import.meta.env.VITE_APP_NAME ?? '';

void createInertiaApp({
    title: (title) => (title ? `${title} | ${appName}` : appName),
    // The built-in bar injects styles; app.scss draws the indicator instead.
    progress: false,
});

if (typeof document !== 'undefined') {
    // Where the page visit under way is going, so retry goes there again.
    let heading: URL | null = null;
    let signedIn = false;
    let account: number | undefined;

    // A page that never comes is given up on. Inertia drops the answer of a stopped or replaced
    // visit, so a late one cannot write over the page on screen.
    const watchdog = createWatchdog(slowVisit.set, () => {
        const target = heading;
        router.cancelAll({ async: false, prefetch: false });
        toast('error.timeout', 'error', target ? () => router.visit(target) : undefined);
    });
    const tabs = createTabSync(
        () => window.location.replace('/login'),
        () => router.cancelAll(),
    );
    // A page taken back out of the browser's memory is asked for again, signed in or not.
    window.addEventListener('pageshow', (event) => {
        if (event.persisted) window.location.reload();
    });
    const progress = pageProgress;
    guardRemember(router, () => window.location.pathname);
    const kindOf = (visit: Parameters<typeof visitKind>[0]) => visitKind(visit, window.location.pathname);

    router.on('before', (event) => {
        const { visit } = event.detail;
        if (signedIn && visit.method !== 'get') visit.headers[SIGNED_IN] = '1';
    });
    router.on('start', (event) => {
        const { visit } = event.detail;
        const kind = kindOf(visit);
        if (kind === 'silent') return;
        tabs.sent(visit.method);
        progress.start();
        // A block filling itself in is none of the screen's business beyond the progress line.
        if (kind === 'async') return;
        lastVisit.method = visit.method;
        heading = kind === 'page' ? visit.url : null;
        if (kind === 'page') pageLoading.start(visit.url.pathname);
        if (visit.method === 'get') watchdog.start();
        else watchdog.finish();
    });
    router.on('finish', (event) => {
        const { visit } = event.detail;
        // The address has changed by now, so only what does not depend on it is read.
        const kind = visitKind(visit, visit.url.pathname);
        if (kind === 'silent') return;
        progress.finish();
        if (kind === 'async') return;
        throttle.done();
        heading = null;
        watchdog.finish();
        pageLoading.finish();
    });
    // The toast below is the whole answer to a request that never arrived, so the rejection Inertia
    // passes on has nobody left to tell. Cancelling it in `networkError` would strand a prefetch.
    window.addEventListener('unhandledrejection', (event) => {
        if (event.reason?.name === 'HttpNetworkError') event.preventDefault();
    });
    // A script of the next page that does not arrive: asking for that page again only reads.
    window.addEventListener('vite:preloadError', () => {
        const target = heading ?? new URL(window.location.href);
        toast('error.network', 'error', () => window.location.assign(target));
    });
    router.on('networkError', () => {
        const target = heading;
        toast('error.network', 'error', () => (target ? router.visit(target) : router.reload()));
    });
    // The application's own error screen arrives as a page. Anything else comes from a web server
    // in front of it or a crash, and Inertia would open it as a raw document in a dialog.
    router.on('httpException', (event) => {
        const { response } = event.detail;
        if (expired(response.headers)) {
            event.preventDefault();
            return;
        }
        // Too many submissions: the form stays as typed and says how long to wait.
        if (response.status === 429 && lastVisit.method !== 'get') {
            event.preventDefault();
            if (!throttle.refused(Number(response.headers['retry-after']))) toast('error.429', 'error');
            return;
        }
        // Larger than is taken at all: the form stays as typed, to be shortened.
        if (response.status === 413) {
            event.preventDefault();
            toast('error.413', 'error');
            return;
        }
        // In development that document is the debug page.
        if (response.headers['x-inertia'] || (import.meta.env.DEV && response.status === 500)) return;
        event.preventDefault();
        const target = heading;
        toast('error.503', 'error', target ? () => router.visit(target) : undefined);
    });
    router.on('navigate', (event) => {
        const next = event.detail.page.props.user?.id ?? 0;
        // Pages fetched ahead showed the header of the account that fetched them.
        if (account !== undefined && account !== next) router.flushAll();
        account = next;
        signedIn = next !== 0;
        // An error page may come without the shared props, which says nothing about the account.
        if ('user' in event.detail.page.props) tabs.shown(next, event.detail.page.props.signedOut === true);
        document.documentElement.lang = String(event.detail.page.props.locale).replace('_', '-');
        document.documentElement.dir = event.detail.page.props.direction;
    });

    if (import.meta.env.DEV) {
        document.addEventListener('laravel:restarted', (event) => {
            event.preventDefault();
            router.reload();
        });
    }
}
