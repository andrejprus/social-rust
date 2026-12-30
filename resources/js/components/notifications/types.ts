import type { Key } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import type { IconName } from '../AppIcon';

export type Standing = 'open' | 'accepted' | 'declined' | 'cancelled' | 'expired' | 'replaced';

export interface NotificationRow {
    id: number;
    kind: string;
    direct: boolean;
    reason: string;
    day: string;
    dayName: 'today' | 'yesterday' | null;
    occurredAt: string;
    unread: boolean;
    fresh: boolean;
    important: boolean;
    pinned: boolean;
    snoozedUntil: string | null;
    deadlineAt: string | null;
    actor: PersonSummary | null;
    available: boolean;
    snippet: string | null;
    standing: Standing | null;
    group: string | null;
}

/** The most the counter says; past it, only that there are more. */
export const COUNT_LIMIT = 99;

export const shownCount = (unread: number) => (unread > COUNT_LIMIT ? `${COUNT_LIMIT}+` : String(unread));

export function iconOfKind(kind: string): IconName {
    const icons: Record<string, IconName> = {
        reply: 'reply',
        thread_reply: 'reply',
        followed_reply: 'messages',
        post_comment: 'messages',
        outcome: 'success',
        comment_mention: 'at',
        post_mention: 'at',
        reaction: 'react',
        friend_request: 'user-plus',
        friend_accepted: 'friends',
        introduction: 'friends',
        new_follower: 'rss',
        follow_request: 'rss',
        coauthor_invite: 'edit',
        coauthor_withdrawn: 'posts',
        post_expiring: 'clock',
        promotion_request: 'edit',
    };

    return icons[kind] ?? 'shield';
}

/** The sentence of a row. A source that is gone is named by nothing. */
export function sentence(t: (key: Key, replace?: Record<string, string | number>) => string, row: NotificationRow) {
    if (!row.available) return t('notification.unavailable_title');

    return t(`notification.kind_${row.kind}` as Key, { name: row.actor?.name ?? t('notification.someone') });
}
