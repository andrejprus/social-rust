import type { Source } from '../../lib/insights';
import type { IconName } from '../AppIcon';

export type Filters = Record<'period' | 'from' | 'to' | 'compare' | 'source' | 'format' | 'post', string>;

export interface Screen {
    key: 'reach' | 'reading';
    path: string;
    icon: IconName;
}

/** One publication as the filter offers it. */
export interface Choice {
    id: string;
    excerpt: string;
    format: string;
}

/** What every screen of the statistics is given. */
export interface InsightsProps {
    screens: Screen[];
    filters: Filters;
    sources: Source[];
    choices: Choice[];
    minimum: number;
}

export const sourceIcons: Record<Source, IconName> = {
    feed: 'feed',
    topic: 'rss',
    wall: 'user',
    direct: 'link',
    link: 'key',
    embed: 'copy',
    notification: 'notifications',
    search: 'search',
    external: 'forward',
    reader: 'reveal',
};
