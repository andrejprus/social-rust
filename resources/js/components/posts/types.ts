import type { PersonSummary } from '../../types';
import type { IconName } from '../AppIcon';

export type PostAudience = 'everyone' | 'members' | 'friends' | 'close' | 'custom' | 'only_me';

export const postAudiences: PostAudience[] = ['everyone', 'members', 'friends', 'close', 'custom', 'only_me'];

export const postAudienceIcons: Record<PostAudience, IconName> = {
    everyone: 'everyone',
    members: 'groups',
    friends: 'friends',
    close: 'heart',
    custom: 'list-check',
    only_me: 'lock',
};

export interface Choice {
    audience: PostAudience;
    comment: PostAudience;
    includePeople: number[];
    excludePeople: number[];
    includeCircles: number[];
    excludeCircles: number[];
    allowEmbed: boolean;
    allowReposts: boolean;
    indexable: boolean;
    inCatalog: boolean;
}

/** The choice as the server's forms name it. */
export function choiceInput(choice: Choice, keepMembers = false) {
    return {
        audience: choice.audience,
        comment: choice.comment,
        include_people: choice.includePeople,
        exclude_people: choice.excludePeople,
        include_circles: choice.includeCircles,
        exclude_circles: choice.excludeCircles,
        keep_members: keepMembers,
        allow_embed: choice.allowEmbed,
        allow_reposts: choice.allowReposts,
        indexable: choice.indexable,
        in_catalog: choice.inCatalog,
    };
}

export type MarkKind = 'bold' | 'italic' | 'strike' | 'highlight' | 'code' | 'link' | 'mention';

/** Formatting over a block's text; the ends count the way strings do here. */
export interface Mark {
    type: MarkKind;
    from: number;
    to: number;
    href?: string;
    /** Who a mention means; only the author's editor knows. */
    user?: number;
    /** What a reader is shown about a mention. */
    seen?: Seen;
}

export interface Seen {
    href: string | null;
    reason: 'pending' | 'declined' | 'unavailable' | null;
    me: boolean;
    renamed: string | null;
    key: string | null;
}

export type ListStyle = 'bullet' | 'ordered' | 'check';

export interface Item {
    text: string;
    marks?: Mark[];
    depth: number;
    checked: boolean;
}

export type Ratio = 'even' | 'first_wide' | 'last_wide';

export interface PictureBlock {
    type: 'image';
    key: string;
    media: number;
    url: string;
    alt: string;
    caption: string | null;
    width: number;
    height: number;
    full_width?: boolean;
}

export interface Column {
    blocks: PostBlock[];
}

export type PostBlock =
    | { type: 'paragraph'; key: string; text: string; marks?: Mark[]; align?: 'center' | null }
    | { type: 'heading'; key: string; level: 2 | 3; text: string; marks?: Mark[] }
    | { type: 'quote'; key: string; text: string; marks?: Mark[]; source?: string | null }
    | { type: 'list'; key: string; style: ListStyle; start: number; continues: boolean; items: Item[] }
    | { type: 'code'; key: string; language: string; line_numbers: boolean; text: string }
    | { type: 'divider'; key: string }
    | { type: 'card'; key: string; text: string; marks?: Mark[] }
    | { type: 'columns'; key: string; ratio: Ratio; mobile_order: number[]; columns: Column[] }
    | PictureBlock;

export type BlockKind = PostBlock['type'];

export type PostStage = 'draft' | 'shelved' | 'published' | 'archived' | 'trashed';

export interface PostView {
    id: string;
    author: PersonSummary;
    blocks: PostBlock[];
    language: string;
    topics: string[];
    stage: PostStage;
    publishedAt: string | null;
    editedAt: string | null;
    editNote: string | null;
    /** Readers may look at how it was corrected. */
    historyPublic: boolean;
}
