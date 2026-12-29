import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import type { SidebarWidth } from '../types';

export const sidebarWidths: SidebarWidth[] = ['narrow', 'standard', 'wide'];
export const MAX_PINS = 8;

/** `keys` with `key` moved one place; unchanged at either end. */
export function moved(keys: string[], key: string, by: -1 | 1): string[] {
    const from = keys.indexOf(key);
    const to = from + by;
    if (from < 0 || to < 0 || to >= keys.length) return keys;
    const next = [...keys];
    [next[from], next[to]] = [next[to], next[from]];

    return next;
}

/** The owner's pins and sidebar, and the one request that changes them. */
export function useArrangement() {
    const { pinned, sidebar } = usePage().props.navigation;
    const keys = pinned.map((item) => item.key);
    const [running, setRunning] = useState<string | null>(null);

    const save = (name: string, change: { pinned?: string[]; collapsed?: boolean; width?: SidebarWidth }) =>
        router.put(
            '/settings/navigation',
            { pinned: keys, collapsed: sidebar.collapsed, width: sidebar.width, ...change },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setRunning(name),
                onFinish: () => setRunning(null),
            },
        );

    return {
        keys,
        sidebar,
        running,
        full: keys.length >= MAX_PINS,
        toggle: (key: string) =>
            save(`pin:${key}`, {
                pinned: keys.includes(key) ? keys.filter((other) => other !== key) : [...keys, key],
            }),
        move: (key: string, by: -1 | 1) => save(`move:${key}:${by}`, { pinned: moved(keys, key, by) }),
        collapse: (collapsed: boolean) => save('collapse', { collapsed }),
        resize: (by: -1 | 1) => {
            const width = sidebarWidths[sidebarWidths.indexOf(sidebar.width) + by];
            if (width) save(`resize:${by}`, { width });
        },
    };
}
