import { createInertiaApp, router } from '@inertiajs/react';

import { lastVisit, pageLoading } from './lib/loading';
import { BACKGROUND } from './lib/poll';
import { toast } from './lib/toast';
import { createWatchdog, slowVisit } from './lib/visits';

// The same value on the server and in the browser, so rendering matches.
const appName = import.meta.env.VITE_APP_NAME ?? '';

void createInertiaApp({
    title: (title) => (title ? `${title} | ${appName}` : appName),
    // The built-in bar injects styles; app.scss draws the indicator instead.
    progress: false,
});

if (typeof document !== 'undefined') {
    let loading: number | undefined;

    // Where a failed visit was going, so retry goes there again.
    let heading: URL | null = null;

    // A page that never comes is given up on. Inertia drops the answer of a stopped or replaced
    // visit, so a late one cannot write over the page on screen.
    const watchdog = createWatchdog(slowVisit.set, () => {
        const target = heading;
        router.cancelAll({ async: false, prefetch: false });
        toast('error.timeout', 'error', target ? () => router.visit(target) : undefined);
    });

    const background = (headers: Record<string, unknown> | undefined) =>
        Object.keys(BACKGROUND).every((name) => headers?.[name] !== undefined);

    router.on('start', (event) => {
        if (background(event.detail.visit.headers)) return;
        const { method, url, only, except, prefetch, async } = event.detail.visit;
        const leaving = url.pathname !== window.location.pathname;
        heading = null;
        if (!prefetch && !async) lastVisit.method = method;
        if (method === 'get' && leaving && !prefetch && !async && !only.length && !except.length) {
            heading = url;
            pageLoading.start(url.pathname);
        }
        if (!prefetch && !async) {
            if (method === 'get') watchdog.start();
            else watchdog.finish();
        }
        window.clearTimeout(loading);
        loading = window.setTimeout(() => document.documentElement.classList.add('is-loading'), 250);
    });
    router.on('finish', (event) => {
        if (background(event.detail.visit.headers)) return;
        const { async, prefetch } = event.detail.visit;
        if (!async && !prefetch) watchdog.finish();
        pageLoading.finish();
        window.clearTimeout(loading);
        document.documentElement.classList.remove('is-loading');
    });
    // After a rejected form the first field with a message gets the focus.
    router.on('error', () => {
        window.setTimeout(() => document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(), 50);
    });
    router.on('networkError', () => {
        const target = heading;
        toast('error.network', 'error', () => (target ? router.visit(target) : router.reload()));
    });
    // The application's own error screen arrives as a page. Anything else comes from a web server
    // in front of it or a crash, and Inertia would open it as a raw document in a dialog.
    router.on('httpException', (event) => {
        const { response } = event.detail;
        // In development that document is the debug page.
        if (response.headers['x-inertia'] || (import.meta.env.DEV && response.status === 500)) return;
        event.preventDefault();
        const target = heading;
        toast('error.503', 'error', target ? () => router.visit(target) : undefined);
    });
    router.on('navigate', (event) => {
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
