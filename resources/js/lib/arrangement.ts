import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import type { SidebarWidth } from '../types';

export const sidebarWidths: SidebarWidth[] = ['narrow', 'standard', 'wide'];
export const MAX_PINS = 8;

export type PinAction = 'pin' | 'unpin' | 'up' | 'down';

type Change = { pin: string; action: PinAction } | { collapsed: boolean } | { width: SidebarWidth };

/**
 * The owner's pins and sidebar, and the request that changes them. Only what changed is sent:
 * the server applies it to what it has stored.
 */
export function useArrangement() {
    const { pinned, sidebar } = usePage().props.navigation;
    const keys = pinned.map((item) => item.key);
    const [running, setRunning] = useState<string | null>(null);

    const save = (name: string, change: Change) =>
        router.put('/settings/navigation', change, {
            preserveScroll: true,
            preserveState: true,
            onStart: () => setRunning(name),
            onFinish: () => setRunning(null),
        });

    return {
        keys,
        sidebar,
        running,
        full: keys.length >= MAX_PINS,
        toggle: (key: string) => save(`pin:${key}`, { pin: key, action: keys.includes(key) ? 'unpin' : 'pin' }),
        move: (key: string, action: 'up' | 'down') => save(`move:${key}:${action}`, { pin: key, action }),
        collapse: (collapsed: boolean) => save('collapse', { collapsed }),
        resize: (by: -1 | 1) => {
            const width = sidebarWidths[sidebarWidths.indexOf(sidebar.width) + by];
            if (width) save(`resize:${by}`, { width });
        },
    };
}
