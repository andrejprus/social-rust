import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import type { NavItem } from '../types';
import { pathOf } from './nav';

const STORE = 'origin-section';

export const forgetOrigin = () => window.sessionStorage.removeItem(STORE);

/**
 * The section the person came from, while a screen outside every section is open, so there is a
 * way back to it. Only the key of the section is kept, never an address, and only for this tab.
 */
export function useOrigin(): NavItem | null {
    const { url, props } = usePage();
    const { modules } = props.navigation;
    const [origin, setOrigin] = useState<NavItem | null>(null);
    const path = pathOf(url);

    useEffect(() => {
        if (modules.length === 0) {
            forgetOrigin();
            setOrigin(null);
            return;
        }
        const here = modules.find((module) => module.path === path);
        if (here) {
            window.sessionStorage.setItem(STORE, here.key);
            setOrigin(null);
            return;
        }
        const key = window.sessionStorage.getItem(STORE);
        setOrigin(modules.find((module) => module.key === key) ?? null);
    }, [path, modules]);

    return origin;
}
