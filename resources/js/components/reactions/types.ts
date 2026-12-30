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
    /** The signs of a made set, in the order offered. Nothing for the built-in ones. */
    offer?: string[] | null;
    /** What the author of the post gave, told apart from the others. */
    author?: string[];
    /** The reader is that author: their own signs are not among the numbers. */
    byAuthor?: boolean;
    animate: boolean;
    vibrate: boolean;
}

export const reactionKeys = ['like', 'love', 'laugh', 'wow', 'sad', 'insightful'] as const;
export type ReactionKey = (typeof reactionKeys)[number];

/** The drawing of a sign of a made set, which a summary names by its token. */
export interface Sign {
    label: string;
    image: string;
}

export type SignCatalogue = Record<string, Sign>;
