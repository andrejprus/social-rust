import type { ReactionSummary } from '../reactions/types';

export interface ReplyPerson {
    name: string;
    handle: string | null;
    avatarUrl: string | null;
}

export interface ReplyQuote {
    /** Nothing where the words may not be shown. */
    text: string | null;
    changed: boolean;
    /** The reply quoted; nothing for a quote of the post. */
    source: number | null;
    available: boolean;
}

/** One reply as the reader gets it. A `gone` one is an empty place holding those under it. */
export interface ReplyView {
    id: number;
    parentId: number | null;
    depth: number;
    replies: number;
    newBelow: number;
    gone: boolean;
    author: ReplyPerson | null;
    anonymous: boolean;
    own: boolean;
    byPostAuthor: boolean;
    body: string;
    createdAt: string | null;
    editedAt: string | null;
    note: string | null;
    version: number;
    private: boolean;
    replyingTo: { id: number; name: string | null; anonymous: boolean } | null;
    to: string[];
    quote: ReplyQuote | null;
    image: { url: string; width: number; height: number; alt: string } | null;
    unread: 'new' | 'edited' | null;
    reactions: ReactionSummary | null;
    /** Asks something; on the first reply of a branch. */
    question: boolean;
    solved: boolean;
    marks: Mark[];
    related: Related[];
}

export interface Mark {
    kind: 'pinned' | 'solution' | 'editorial' | 'clarification' | 'justification';
    note: string | null;
    /** Another solution has taken its place. */
    earlier: boolean;
}

/** A reply named beside another. */
export interface Related {
    id: number;
    name: string | null;
    excerpt: string;
}

export interface Branch {
    id: number;
    view: 'auto' | 'open' | 'closed';
    position: number | null;
    nodes: ReplyView[];
}

/** What the post author decided about replies. */
export interface DiscussionSettings {
    opensAt: string | null;
    closesAt: string | null;
    note: string | null;
    policy: 'everyone' | 'mentioned';
    openRoot: number | null;
    multiple: boolean;
}

export type ClosedReason = 'post' | 'audience' | 'not_yet' | 'ended' | 'mentioned';

export interface ThreadMeta {
    total: number;
    unread: number;
    closed: ClosedReason | null;
    /** The one branch that still takes replies after the closing time. */
    openRoot: number | null;
    opensAt: string | null;
    closesAt: string | null;
    closingNote: string | null;
    settings: DiscussionSettings | null;
    pinned: Related | null;
    /** The reader may add editorial notes. */
    editor: boolean;
    order: 'chronological' | 'newest_first';
    authorFirst: number | null;
    focus: number | null;
    missing: boolean;
    between: string[] | null;
    postAuthor: boolean;
    latest: number;
    limit: number;
    keys: boolean;
    written: number | null;
}

export interface ThreadProps {
    thread?: ThreadMeta;
    roots?: { data: Branch[] };
    [key: string]: unknown;
}

/** Words picked to be quoted: of the post, or of the reply `source`. */
export interface Picked {
    source: number | null;
    text: string;
    short: boolean;
}

/** What names a reply in the page, for scrolling to it. */
export const anchorOf = (id: number) => `comment-${id}`;
