import { usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useInboxSignal } from '../lib/inbox';
import { useT } from '../lib/i18n';
import { useLookup } from '../lib/lookup';
import { useEvery } from '../lib/poll';
import { closeShown, usePushSignal } from '../lib/push';
import { Disclosure } from './Disclosure';
import { NotificationPanel } from './NotificationPanel';
import { shownCount } from './notifications/types';

export const BELL_MS = 60_000;

/**
 * The number of unread events. A page brings its own; while it stays open the number is asked
 * for again, at once when another tab changes something or this one is looked at again.
 */
function useUnread() {
    const shared = usePage().props.notifications;
    const lookup = useLookup();
    const [fresh, setFresh] = useState<{ from: typeof shared; unread: number }>();
    const ask = async () => {
        const { unread, read } = await lookup.get<{ unread: number; read?: number[] }>('/notifications/summary');
        closeShown(read ?? []);
        setFresh({ from: shared, unread });
    };
    useEvery(BELL_MS, ask);
    const now = () => void ask().catch(() => {});
    useInboxSignal(now);
    usePushSignal(now);

    return fresh && fresh.from === shared ? fresh.unread : (shared?.unread ?? 0);
}

export function NotificationBell() {
    const t = useT();
    const unread = useUnread();

    return (
        <Disclosure
            label={unread > 0 ? t('notification.bell_count', { count: shownCount(unread) }) : t('nav.notifications')}
            icon="notifications"
            triggerClass="btn-round counted"
            trigger={
                unread > 0 && (
                    <span aria-hidden="true" className="count">
                        {shownCount(unread)}
                    </span>
                )
            }
        >
            <NotificationPanel />
        </Disclosure>
    );
}
