import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';

// The Vite plugin also evaluates this module on the server, where there is no document.
const appName =
    typeof document === 'undefined'
        ? ''
        : (document.querySelector<HTMLMetaElement>('meta[name="application-name"]')?.content ?? '');

void createInertiaApp({
    title: (title) => (title ? `${title} | ${appName}` : appName),
    progress: {
        color: '#c2410c',
    },
});

if (typeof document !== 'undefined') {
    router.on('navigate', (event) => {
        document.documentElement.lang = String(event.detail.page.props.locale).replace('_', '-');
    });
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
