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

export interface PictureBlock {
    type: 'image';
    key: string;
    media: number;
    url: string;
    alt: string;
    caption: string | null;
    width: number;
    height: number;
}

export type PostBlock = { type: 'paragraph'; key: string; text: string } | PictureBlock;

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
