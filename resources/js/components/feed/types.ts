import type { IconName } from '../AppIcon';
import type { PostView } from '../posts/types';

export type FeedTab = 'all' | 'following' | 'close' | 'faves';

export const tabIcons: Record<FeedTab, IconName> = { all: 'home', following: 'rss', close: 'heart', faves: 'star' };

export interface FeedItem {
    id: string;
    post: PostView;
    unread: boolean;
    newSinceVisit: boolean;
    fave: boolean;
}

export type EmptyReason = 'filtered' | 'no_sources' | 'muted' | 'quiet';

export interface FeedPosts {
    data: FeedItem[];
    empty: EmptyReason | null;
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
