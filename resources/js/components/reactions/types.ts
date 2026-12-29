export interface ReactionCount {
    key: string;
    count: number;
}

/** The reactions to one post or reply as this reader is told them. */
export interface ReactionSummary {
    mine: string[];
    /** Nothing where numbers are not for this reader. */
    counts: ReactionCount[] | null;
    people: number | null;
    marks: number | null;
    hidden: 'choice' | 'vote' | null;
    /** Several signs may be given at once. */
    multiple: boolean;
    /** The sign a single tap gives. */
    quick: string;
    animate: boolean;
    vibrate: boolean;
}

export const reactionKeys = ['like', 'love', 'laugh', 'wow', 'sad', 'insightful'] as const;
export type ReactionKey = (typeof reactionKeys)[number];
