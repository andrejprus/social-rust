import { useSyncExternalStore } from 'react';

const nothing = () => () => {};

/**
 * Whether the page has come alive. Before that the browser would send a form by itself, so a
 * button that must not do that stays disabled until then.
 */
export const useHydrated = () =>
    useSyncExternalStore(
        nothing,
        () => true,
        () => false,
    );
