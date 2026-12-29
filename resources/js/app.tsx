import { createInertiaApp, router } from '@inertiajs/react';

import { toast } from './lib/toast';

// The same value on the server and in the browser, so rendering matches.
const appName = import.meta.env.VITE_APP_NAME ?? '';

void createInertiaApp({
    title: (title) => (title ? `${title} | ${appName}` : appName),
    // The built-in bar injects styles; app.scss draws the indicator instead.
    progress: false,
});

if (typeof document !== 'undefined') {
    let loading: number | undefined;

    router.on('start', () => {
        loading = window.setTimeout(() => document.documentElement.classList.add('is-loading'), 250);
    });
    router.on('finish', () => {
        window.clearTimeout(loading);
        document.documentElement.classList.remove('is-loading');
    });
    // After a rejected form the first field with a message gets the focus.
    router.on('error', () => {
        window.setTimeout(() => document.querySelector<HTMLElement>('[aria-invalid="true"]')?.focus(), 50);
    });
    router.on('networkError', () => {
        toast('error.network', 'error', () => router.reload());
    });
    router.on('navigate', (event) => {
        document.documentElement.lang = String(event.detail.page.props.locale).replace('_', '-');
    });

    if (import.meta.env.DEV) {
        document.addEventListener('laravel:restarted', (event) => {
            event.preventDefault();
            router.reload();
        });
    }
}
