import { useSyncExternalStore } from 'react';

function subscribe(changed: () => void) {
    window.addEventListener('online', changed);
    window.addEventListener('offline', changed);

    return () => {
        window.removeEventListener('online', changed);
        window.removeEventListener('offline', changed);
    };
}

/** Whether the browser has a network. The server takes it that the visitor has one. */
export const useOnline = () =>
    useSyncExternalStore(
        subscribe,
        () => navigator.onLine,
        () => true,
    );
