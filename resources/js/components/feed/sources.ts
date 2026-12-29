import type { PersonSummary } from '../../types';
import type { PostView } from '../posts/types';
import type { FeedTab } from './types';

/** A feed a mute applies to; `every` is all of them. */
export type MuteTab = FeedTab | 'every';

export const muteTabs: MuteTab[] = ['every', 'all', 'following', 'close', 'faves'];

export interface Quiet {
    id: number;
    tab: MuteTab;
    until: string | null;
    reason: string;
}

export interface Source {
    person: PersonSummary;
    following: boolean;
    friend: boolean;
    faveRank: number;
    pausedUntil: string | null;
    paused: boolean;
    mutes: Quiet[];
}

export interface TopicSource {
    key: string;
    followed: boolean;
    mutes: Quiet[];
}

export interface SourceReturn {
    date: string;
    mute: number | null;
    author: number | null;
    name: string | null;
    topic: string | null;
    tab: MuteTab;
}

export interface SourceAudit {
    silent: { person: PersonSummary; following: boolean; lastPostAt: string | null }[];
    unseen: { person: PersonSummary; following: boolean }[];
    duplicates: { first: PersonSummary; second: PersonSummary; shared: number }[];
    lost: { author: number; since: string | null }[];
}

export interface SourceComparison {
    first: PersonSummary;
    second: PersonSummary;
    weeks: { from: string; first: number; second: number }[];
}

export interface Addition {
    person: PersonSummary | null;
    topic: string | null;
    via: string;
}

export interface SourcePreview {
    kind: 'author' | 'topic' | null;
    key: string;
    name: string | null;
    following: boolean;
    /** Asked for and not yet approved. */
    requested: boolean;
    posts: PostView[];
}

/** What a mute is about. */
export interface MuteTarget {
    kind: 'author' | 'topic';
    key: string;
    name: string;
}

/** What a change to the sources can alter on their screen; a source looked up stays in view. */
export const CHANGED_SOURCES = ['people', 'topics', 'returns', 'accidental', 'audit', 'status', 'navigation'];
