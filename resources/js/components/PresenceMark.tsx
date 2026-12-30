import { useRef } from 'react';

import { useT, type Key } from '../lib/i18n';
import { useOnline } from '../lib/network';
import { retryPresence, usePresence, type PresenceState, type PresenceStatus } from '../lib/presence';
import { AppIcon, type IconName } from './AppIcon';
import { Skeleton } from './Loading';

export const presenceIcons: Record<PresenceState, IconName> = {
    online: 'circle-dot',
    busy: 'forbidden',
    away: 'clock',
    offline: 'offline',
    unknown: 'unknown',
};

/** Somebody's online status in words, with an icon: the colour alone says nothing. */
export function PresenceMark({ id, initial }: { id: number; initial?: PresenceStatus | null }) {
    const t = useT();
    const online = useOnline();
    const element = useRef<HTMLParagraphElement>(null);
    const live = usePresence(id, element);
    const status = live.status ?? initial;
    // Without a connection the last word is not shown as if it were current.
    const stale = !online || live.failed;

    return (
        <p ref={element} className="presence-mark" data-state={stale ? 'unknown' : status?.state}>
            {stale ? (
                <>
                    <AppIcon name="offline" />
                    {t(online ? 'presence.not_refreshed' : 'presence.no_connection')}
                    {online && (
                        <button type="button" className="link" onClick={retryPresence}>
                            <AppIcon name="refresh" />
                            {t('state.retry')}
                        </button>
                    )}
                </>
            ) : !status ? (
                <Skeleton shape="mark" />
            ) : (
                <>
                    <AppIcon name={presenceIcons[status.state]} />
                    {t(`presence.state_${status.state}` as Key)}
                    {status.reason && ` · ${t(`presence.reason_${status.reason}` as Key)}`}
                    {status.seen && ` · ${t(`presence.seen_${status.seen}` as Key)}`}
                </>
            )}
        </p>
    );
}
