import { usePage } from '@inertiajs/react';

import { useArrangement } from '../lib/arrangement';
import { useT, type Key } from '../lib/i18n';
import { IconButton } from './IconButton';

/** Keeps a section in the sidebar, or takes it out again. */
export function PinButton({ module }: { module: string }) {
    const t = useT();
    const { keys, running, full, toggle } = useArrangement();
    const pinned = keys.includes(module);
    // The tabs are always in view.
    if (usePage().props.navigation.tabs.some((tab) => tab.key === module)) return null;

    return (
        <IconButton
            icon={pinned ? 'unpin' : 'pin'}
            label={t(pinned ? 'sidebar.unpin' : 'sidebar.pin', { name: t(`nav.${module}` as Key) })}
            align="end"
            aria-pressed={pinned}
            disabled={!pinned && full}
            busy={running === `pin:${module}`}
            onClick={() => toggle(module)}
        />
    );
}
