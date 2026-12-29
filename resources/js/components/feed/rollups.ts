/**
 * Folds a run of posts into one summary: what came out at night, and several posts of one
 * author on one day. Only what is already on the page is folded, so counts and pages stay.
 */
import { dayIn } from './days';
import type { FeedItem } from './types';

/** Fewer than this stand on their own. */
export const ROLLUP_FROM = 3;
/** Posts out before this hour of the reader's clock came out at night. */
const NIGHT_ENDS = 6;

export interface Rollup {
    key: string;
    night: boolean;
    day: string;
    items: FeedItem[];
}

export type Row = { rollup: Rollup } | { item: FeedItem };

export const rowItems = (row: Row): FeedItem[] => ('item' in row ? [row.item] : row.rollup.items);

/** The hour of the reader's clock, from 0 to 23; a zone nobody knows counts as UTC. */
export function hourIn(at: string, zone: string): number {
    try {
        const text = new Intl.DateTimeFormat('en-GB', { timeZone: zone, hour: '2-digit', hourCycle: 'h23' }).format(
            new Date(at),
        );

        return Number(text);
    } catch {
        return new Date(at).getUTCHours();
    }
}

/**
 * The rows of a list, newest first. A summary stands where its newest post did. Posts in
 * `loose` were already read on their own and are not taken out of the reader's sight.
 */
export function rollups(
    items: FeedItem[],
    zone: string,
    wanted: { night: boolean; day: boolean },
    loose: ReadonlySet<string> = new Set(),
): Row[] {
    const groups = new Map<string, Rollup>();
    const member = new Map<string, string>();
    const gather = (night: boolean, keyOf: (item: FeedItem, day: string) => string | null) => {
        const found = new Map<string, FeedItem[]>();
        for (const item of items) {
            const at = item.post.publishedAt;
            // What the reader wrote is never folded away.
            if (!at || item.from === 'own' || loose.has(item.id) || member.has(item.id)) continue;
            const key = keyOf(item, dayIn(at, zone));
            if (key) found.set(key, [...(found.get(key) ?? []), item]);
        }
        for (const [key, held] of found) {
            if (held.length < ROLLUP_FROM) continue;
            groups.set(key, { key, night, day: dayIn(held[0].post.publishedAt!, zone), items: held });
            for (const item of held) member.set(item.id, key);
        }
    };
    if (wanted.night) {
        gather(true, (item, day) => (hourIn(item.post.publishedAt!, zone) < NIGHT_ENDS ? `night:${day}` : null));
    }
    if (wanted.day) gather(false, (item, day) => `day:${item.post.author.id}:${day}`);
    const placed = new Set<string>();

    return items.flatMap((item): Row[] => {
        const key = member.get(item.id);
        if (!key) return [{ item }];
        if (placed.has(key)) return [];
        placed.add(key);

        return [{ rollup: groups.get(key)! }];
    });
}

/** The posts of a summary from the first on, those of one hour together. */
export function byHour(items: FeedItem[], zone: string): { hour: number; items: FeedItem[] }[] {
    const ordered = [...items].sort((a, b) => Date.parse(a.post.publishedAt!) - Date.parse(b.post.publishedAt!));
    const hours: { hour: number; items: FeedItem[] }[] = [];
    for (const item of ordered) {
        const hour = hourIn(item.post.publishedAt!, zone);
        const last = hours.at(-1);
        if (last?.hour === hour) last.items.push(item);
        else hours.push({ hour, items: [item] });
    }

    return hours;
}
