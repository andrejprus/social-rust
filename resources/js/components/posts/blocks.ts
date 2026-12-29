/** What the server does with blocks, for the counter, the preview and the screen. */

import type { FormDataConvertible } from '@inertiajs/core';

import { visibleLength } from './text';
import type { BlockKind, Mark, PictureBlock, PollBlock, PostBlock } from './types';

export const codeLanguages = [
    'plaintext',
    'bash',
    'css',
    'javascript',
    'json',
    'python',
    'rust',
    'sql',
    'typescript',
    'xml',
];

export const freshKey = () => `b${Math.random().toString(36).slice(2, 10)}`;

/** Every block, those inside columns after their columns, in reading order. */
export function walk(blocks: PostBlock[]): PostBlock[] {
    return blocks.flatMap((block) =>
        block.type === 'columns' ? [block, ...block.columns.flatMap((column) => walk(column.blocks))] : [block],
    );
}

/** The words of one block, without those of blocks inside it. */
export function textsOf(block: PostBlock): string[] {
    switch (block.type) {
        case 'paragraph':
        case 'heading':
        case 'card':
        case 'code':
            return [block.text];
        case 'quote':
            return block.source ? [block.text, block.source] : [block.text];
        case 'list':
            return block.items.map((item) => item.text);
        case 'poll':
            return [block.question, block.hint ?? '', ...block.options.map((option) => option.label)].filter(Boolean);
        default:
            return [];
    }
}

/** Blank lines at both ends do not count, as they are not kept. */
const blankEnds = /^(?:[^\S\n\u00a0]*\n)+|(?:\n[^\S\n\u00a0]*)+$/g;

const counted = (block: PostBlock, text: string) => {
    if (block.type === 'code') return text.trim() === '' ? 0 : visibleLength(text);
    const kept = text.replace(blankEnds, '');

    return /^[^\S\u00a0]*$/.test(kept) ? 0 : visibleLength(kept);
};

export const blocksLength = (blocks: PostBlock[]) =>
    walk(blocks).reduce((sum, block) => sum + textsOf(block).reduce((n, text) => n + counted(block, text), 0), 0);

export const picturesOf = (blocks: PostBlock[]) =>
    walk(blocks).filter((block): block is PictureBlock => block.type === 'image');

export const pollsOf = (blocks: PostBlock[]) => blocks.filter((block): block is PollBlock => block.type === 'poll');

/** Every picture file the blocks name, those of poll answers included. */
export const mediaOf = (blocks: PostBlock[]) =>
    walk(blocks).flatMap((block) => {
        if (block.type === 'image') return [block.media];
        if (block.type === 'poll') return block.options.flatMap((option) => (option.media ? [option.media] : []));

        return [];
    });

/** Something to publish: words or a picture; a divider alone is not. */
export const hasContent = (blocks: PostBlock[]) => blocksLength(blocks) > 0 || mediaOf(blocks).length > 0;

export const plainText = (blocks: PostBlock[]) =>
    walk(blocks)
        .map((block) => textsOf(block).join('\n'))
        .filter((text) => text.trim() !== '')
        .join('\n\n');

/** The blocks as they are sent: a picture is named by its file, without an address. */
export type SentBlock = Record<string, FormDataConvertible>;

export function forSave(blocks: PostBlock[]): SentBlock[] {
    return blocks.map((block): SentBlock => {
        if (block.type === 'columns') {
            return { ...block, columns: block.columns.map((column) => ({ blocks: forSave(column.blocks) })) };
        }
        if (block.type === 'poll') {
            const { state: _state, options, ...poll } = block;

            return {
                ...poll,
                options: options.map(({ key, label, media, alt }) => ({
                    key,
                    label,
                    media: media ?? null,
                    alt: alt ?? '',
                })),
            } as unknown as SentBlock;
        }
        if (block.type !== 'image') return { ...block } as unknown as SentBlock;
        const { key, media, alt, caption, full_width } = block;

        return { type: 'image', key, media, alt, caption: caption || null, full_width: full_width ?? false };
    });
}

/** Changes every picture that `change` knows, wherever it stands. `null` takes it out. */
export function mapPictures(blocks: PostBlock[], change: (picture: PictureBlock) => PictureBlock | null): PostBlock[] {
    return blocks.flatMap((block): PostBlock[] => {
        if (block.type === 'columns') {
            return [
                {
                    ...block,
                    columns: block.columns.map((column) => ({ blocks: mapPictures(column.blocks, change) })),
                },
            ];
        }
        // The picture of an answer is changed like any other; taking it out leaves the answer.
        if (block.type === 'poll') {
            const options = block.options.map((option) => {
                if (!option.media) return option;
                const next = change({
                    type: 'image',
                    key: option.key,
                    media: option.media,
                    alt: option.alt ?? '',
                    caption: null,
                    url: option.url ?? '',
                    width: option.width ?? 0,
                    height: option.height ?? 0,
                });

                return next
                    ? { ...option, url: next.url, width: next.width, height: next.height }
                    : { ...option, media: null, url: undefined };
            });

            return [{ ...block, options }];
        }
        if (block.type !== 'image') return [block];
        const next = change(block);

        return next ? [next] : [];
    });
}

/** Puts a picture beside the block named by the spot; at the end if that block is gone. */
export function placePicture(
    blocks: PostBlock[],
    picture: PictureBlock,
    spot: { key: string; side: 'before' | 'after' } | undefined,
): PostBlock[] {
    let placed = false;
    const into = (list: PostBlock[]): PostBlock[] =>
        list.flatMap((block): PostBlock[] => {
            if (!placed && block.key === spot?.key) {
                placed = true;
                // An empty paragraph only held the place.
                if (block.type === 'paragraph' && block.text === '') return [picture];

                return spot.side === 'before' ? [picture, block] : [block, picture];
            }
            if (block.type !== 'columns') return [block];

            return [{ ...block, columns: block.columns.map((column) => ({ blocks: into(column.blocks) })) }];
        });
    const next = into(blocks);

    return placed ? next : [...next, picture];
}

export interface Segment {
    start: number;
    text: string;
    marks: Mark[];
}

/** The text cut where a mark begins or ends. */
export function segments(text: string, marks: Mark[] = []): Segment[] {
    const cuts = [...new Set([0, text.length, ...marks.flatMap((mark) => [mark.from, mark.to])])]
        .filter((cut) => cut >= 0 && cut <= text.length)
        .sort((a, b) => a - b);

    return cuts.slice(0, -1).map((start, index) => ({
        start,
        text: text.slice(start, cuts[index + 1]),
        marks: marks.filter((mark) => mark.from <= start && mark.to >= cuts[index + 1]),
    }));
}

export const blockIcons = {
    paragraph: 'paragraph',
    heading: 'heading',
    quote: 'quote',
    list: 'list',
    code: 'code-block',
    divider: 'divider',
    card: 'card',
    columns: 'columns',
    image: 'photo',
    poll: 'polls',
} as const satisfies Record<BlockKind, string>;
