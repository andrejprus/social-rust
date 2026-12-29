import type { IconName } from '../AppIcon';
import type { PostView } from '../posts/types';

export type FeedTab = 'all' | 'following' | 'close' | 'faves';

export const tabIcons: Record<FeedTab, IconName> = { all: 'home', following: 'rss', close: 'heart', faves: 'star' };

export interface FeedItem {
    id: string;
    post: PostView;
    /** Not read yet. */
    unread: boolean;
    /** Was on the screen before. */
    seen: boolean;
    newSinceVisit: boolean;
    fave: boolean;
}

export type EmptyReason = 'filtered' | 'no_sources' | 'muted' | 'quiet' | 'rules';

export interface FeedPosts {
    data: FeedItem[];
    empty: EmptyReason | null;
    /** Posts of the slice below and above what is loaded, and when its oldest came out. */
    remaining?: number;
    above?: number;
    oldest?: string | null;
}

/** One reading of the feed: the moment it was taken and how far the log of changes was. */
export interface FeedWindow {
    key: string;
    slice: string;
    seq: number;
    /** A plain chronology, so that a stretch read through can be noted as one. */
    ranged: boolean;
}

export interface FeedFilters {
    source: string;
    format: string;
    period: string;
    read: string;
    language: string;
    zone: string;
}

export interface SourceChoice {
    value: string;
    name?: string;
    topic?: string;
}

export interface Suggestion {
    person: { id: number; name: string; handle: string; avatarUrl: string | null };
    topics: string[];
}
