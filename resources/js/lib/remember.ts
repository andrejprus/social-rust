import type { Router } from '@inertiajs/core';

/**
 * Inertia writes the history entry of the next page a moment before it shows it. What the page
 * being left remembers in that moment would be written back over that entry, with its own address,
 * and a form sent from the new page would then return to the old one.
 */
export function guardRemember(router: Pick<Router, 'remember' | 'on'>, path: () => string) {
    // Where the answer about to be shown is going, when that is another page.
    let next: string | null = null;
    const remember = router.remember.bind(router);
    router.remember = (data, key) => {
        // Once the address is the new one, the entry written is the new page's own.
        if (next === null || next === path()) remember(data, key);
    };
    router.on('beforeUpdate', (event) => {
        const target = new URL(event.detail.page.url, 'http://local').pathname;
        next = target === path() ? null : target;
    });
    router.on('start', (event) => {
        if (!event.detail.visit.async) next = null;
    });
    router.on('navigate', () => {
        next = null;
    });
}
