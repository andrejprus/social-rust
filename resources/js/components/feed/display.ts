/** How the reader's feed is laid out, and what follows from it for one card. */
import type { PostBlock } from '../posts/types';

export interface FeedDisplay {
    layout: 'cards' | 'columns' | 'grid' | 'list';
    textWidth: 'usual' | 'wide';
    /** Characters of a long post shown before the rest is asked for; nought shows it all. */
    teaser: number;
    readingTime: boolean;
    dates: 'relative' | 'full';
    language: boolean;
    avatars: 'photo' | 'initials';
    sourcePath: boolean;
    actions: 'top' | 'bottom';
    rareInMenu: boolean;
    hints: boolean;
    swipe: 'off' | 'left' | 'right';
    focus: boolean;
    readerWidth: 'narrow' | 'usual' | 'wide';
    nightRollup: boolean;
    dayRollup: boolean;
}

export const usualDisplay: FeedDisplay = {
    layout: 'cards',
    textWidth: 'usual',
    teaser: 600,
    readingTime: true,
    dates: 'relative',
    language: false,
    avatars: 'photo',
    sourcePath: false,
    actions: 'top',
    rareInMenu: true,
    hints: true,
    swipe: 'off',
    focus: false,
    readerWidth: 'usual',
    nightRollup: true,
    dayRollup: true,
};

/** Every block of a post, those inside columns among them, in reading order. */
export const flatBlocks = (blocks: PostBlock[]): PostBlock[] =>
    blocks.flatMap((block) =>
        block.type === 'columns' ? block.columns.flatMap((column) => flatBlocks(column.blocks)) : [block],
    );

/** The written words of one block; pictures, polls and rules have none to speak of. */
function textOf(block: PostBlock): string {
    if (block.type === 'list') return block.items.map((item) => item.text).join(' ');

    return 'text' in block ? block.text : '';
}

const length = (blocks: PostBlock[]) => flatBlocks(blocks).reduce((total, block) => total + textOf(block).length, 0);

/** Minutes a post takes to read, at 200 words a minute and never less than one. */
export function readingMinutes(blocks: PostBlock[]): number {
    const words = flatBlocks(blocks).reduce(
        (total, block) => total + textOf(block).split(/\s+/).filter(Boolean).length,
        0,
    );

    return Math.max(1, Math.ceil(words / 200));
}

/** The start of `text`, ended between two words where one is near and never inside a letter. */
export function clip(text: string, max: number): string {
    if (text.length <= max) return text;
    const space = text.lastIndexOf(' ', max);
    let end = space > max / 2 ? space : max;
    const last = text.charCodeAt(end - 1);
    if (last >= 0xd800 && last <= 0xdbff) end -= 1;

    return `${text.slice(0, end).trimEnd()}…`;
}

const within = <T extends { from: number; to: number }>(marks: T[] | undefined, end: number) =>
    marks?.filter((mark) => mark.from < end).map((mark) => ({ ...mark, to: Math.min(mark.to, end) }));

/** A little more than asked is shown whole, so that nothing is held back to hide a few words. */
const SLACK = 80;

/**
 * The first `max` characters of a post as blocks, and whether anything was left out. The words
 * are cut in the data, so that no hidden link stays reachable by the keyboard.
 */
export function teaser(blocks: PostBlock[], max: number): { blocks: PostBlock[]; cut: boolean } {
    if (max <= 0 || length(blocks) <= max + SLACK) return { blocks, cut: false };
    const { kept, cut } = take(blocks, max);

    return { blocks: kept, cut };
}

/** The blocks that fit in `max` characters, the last of them cut short where it can be. */
function take(blocks: PostBlock[], max: number): { kept: PostBlock[]; left: number; cut: boolean } {
    const kept: PostBlock[] = [];
    let left = max;
    for (const block of blocks) {
        const size = length([block]);
        if (left > 0 && size <= left) {
            kept.push(block);
            left -= size;
            continue;
        }
        if (left > 0 && block.type === 'list') {
            const items = [];
            for (const item of block.items) {
                if (left <= 0) break;
                const text = clip(item.text, left);
                items.push({ ...item, text, marks: within(item.marks, text.length - 1) });
                left -= item.text.length;
            }
            kept.push({ ...block, items });
        } else if (left > 0 && block.type === 'columns') {
            // Read column by column, as `flatBlocks` counts them; an emptied column goes.
            const columns = [];
            for (const column of block.columns) {
                if (left <= 0) break;
                const part = take(column.blocks, left);
                if (part.kept.length > 0) columns.push({ ...column, blocks: part.kept });
                left = part.left;
            }
            if (columns.length > 0) kept.push({ ...block, columns });
        } else if (left > 0 && 'text' in block) {
            const text = clip(block.text, left);
            const marks = 'marks' in block ? within(block.marks, text.length - 1) : undefined;
            kept.push({ ...block, text, ...(marks ? { marks } : {}) } as PostBlock);
        }

        return { kept, left: 0, cut: true };
    }

    return { kept, left, cut: false };
}

/** The line a row or a tile shows of a post: its heading, or else its first words. */
export function headline(blocks: PostBlock[]): string {
    const all = flatBlocks(blocks);
    const chosen = all.find((block) => block.type === 'heading') ?? all.find((block) => textOf(block).trim() !== '');

    return chosen ? clip(textOf(chosen), 140) : '';
}

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 31_536_000],
    ['month', 2_592_000],
    ['week', 604_800],
    ['day', 86_400],
    ['hour', 3600],
    ['minute', 60],
];

/** "3 hours ago", from the moment `now`. */
export function ago(at: string, now: number, locale: string): string {
    const seconds = (Date.parse(at) - now) / 1000;
    const [unit, size] = UNITS.find(([, size]) => Math.abs(seconds) >= size) ?? (['second', 1] as const);

    return new Intl.RelativeTimeFormat(locale.replace('_', '-'), { numeric: 'auto' }).format(
        Math.trunc(seconds / size),
        unit,
    );
}

/** How far a finger has to travel to pass a card over. */
export const SWIPE_PX = 80;

/** Whether a move from `start` to `end` is the skip gesture the reader chose. */
export function swiped(
    start: { x: number; y: number },
    end: { x: number; y: number },
    direction: FeedDisplay['swipe'],
): boolean {
    const across = end.x - start.x;

    return (
        direction !== 'off' &&
        Math.abs(end.y - start.y) < SWIPE_PX / 2 &&
        (direction === 'left' ? across <= -SWIPE_PX : across >= SWIPE_PX)
    );
}
