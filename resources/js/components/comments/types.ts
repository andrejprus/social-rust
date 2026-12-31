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
    /** The writer's words as put, where those shown differ. */
    source?: string;
    /** The reader put it out of their own sight. */
    hidden: boolean;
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
    follow: FollowChoice | null;
    promotion: Promotion | null;
    /** Replies in it whose own replies the reader folded. */
    folded: number[];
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

export type ClosedReason = 'post' | 'audience' | 'not_yet' | 'ended' | 'mentioned' | 'unconfirmed' | 'questionnaire';

/** What the reader chose about following a discussion or one of its branches. */
export interface FollowChoice {
    muted: boolean;
    following: boolean;
    untilSolved: boolean;
    notifyOutcome: boolean;
}

/** Where the questions about making a post of a branch stand, for this reader. */
export interface Promotion {
    /** The question put to the reader and not yet answered. */
    request: number | null;
    agreed: boolean;
    /** For the post author. */
    waiting: boolean;
    declined: boolean;
    draft: string | null;
}

export interface ThreadMeta {
    total: number;
    /** New or edited since the reader saw them, muted branches apart. */
    unread: number;
    /** Of those, the ones that are new. */
    unreadNew: number;
    /** A branch whose writers are asked about a post, the reader among them. */
    asked: number | null;
    /** The reader has read this discussion before. */
    returning: boolean;
    follow: FollowChoice | null;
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
