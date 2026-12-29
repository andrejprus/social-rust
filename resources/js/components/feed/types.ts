import type { IconName } from '../AppIcon';
import type { PostView } from '../posts/types';

export type FeedTab = 'all' | 'following' | 'close' | 'faves';
/** What is being read: a tab, or one of the reader's own sets, which the filters name. */
export type Reading = FeedTab | 'set';
export type FeedOrder = 'newest' | 'faves' | 'weighted' | 'friend_replies' | 'discussed';

export const orderIcons: Record<FeedOrder, IconName> = {
    newest: 'clock',
    faves: 'star',
    weighted: 'filter',
    friend_replies: 'friends',
    discussed: 'messages',
};

export const tabIcons: Record<FeedTab, IconName> = {
    all: 'home',
    following: 'rss',
    close: 'heart',
    faves: 'star',
};

/** One of the posts that say the same thing. */
export interface Version {
    id: string;
    author: { id: number; name: string; handle: string; avatarUrl: string | null };
    publishedAt: string | null;
    /** What its author wrote beside the link or the pictures. */
    note: string;
    /** The earliest of them. */
    original: boolean;
    /** The one on the card. */
    shown: boolean;
    own: boolean;
}

export interface Stacked {
    versions: Version[];
    people: number;
    expanded: boolean;
}

export interface FeedItem {
    id: string;
    post: PostView;
    /** Not read yet. */
    unread: boolean;
    /** Was on the screen before. */
    seen: boolean;
    newSinceVisit: boolean;
    fave: boolean;
    /** A friend's, not from anything subscribed to. */
    outside: boolean;
    /** Which of the reader's sources brought it. */
    from?: 'own' | 'followed' | 'topic' | 'friend' | 'set';
    topic?: string | null;
    /** Its author said a correction changed much. */
    corrected?: boolean;
    /** The repeats folded under it. */
    stack?: Stacked | null;
}

export type EmptyReason =
    | 'filtered'
    | 'no_sources'
    | 'muted'
    | 'quiet'
    | 'rules'
    | 'criteria'
    | 'window'
    | 'unavailable';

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
    /** The kept list of an order that is not by time, and whether its positions are pinned. */
    list?: string | null;
    pinned?: boolean;
}

export interface FeedFilters {
    source: string;
    format: string;
    period: string;
    read: string;
    language: string;
    zone: string;
    /** The number of the set being read, or nothing. */
    set: string;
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
