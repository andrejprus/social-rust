/** Stored blocks into the editor's document and back. */

import { Fragment, type Node } from 'prosemirror-model';

import { segments } from '../blocks';
import type { Item, Mark, MarkKind, PollBlock, PostBlock } from '../types';
import { schema } from './schema';

export function inline(text: string, marks: Mark[] = []): Node[] {
    // A mention is made of its whole name, however its parts are formatted.
    const attrs = (mark: Mark) =>
        mark.type === 'link'
            ? { href: mark.href }
            : mark.type === 'mention'
              ? { user: mark.user, label: text.slice(mark.from, mark.to) }
              : null;
    const known = marks.filter((mark) => mark.type !== 'mention' || mark.user !== undefined);

    return segments(text, known).map((segment) =>
        schema.text(
            segment.text,
            segment.marks.map((mark) => schema.mark(mark.type, attrs(mark))),
        ),
    );
}

/** The text of a block and its marks, counted the way strings count. */
export function read(node: Node | Fragment): { text: string; marks?: Mark[] } {
    let text = '';
    const marks: Mark[] = [];
    const open = new Map<string, Mark>();
    node.forEach((child) => {
        const piece = child.text ?? '';
        for (const mark of child.marks) {
            const type = mark.type.name as MarkKind;
            const href = type === 'link' ? (mark.attrs.href as string) : undefined;
            const user = type === 'mention' ? (mark.attrs.user as number) : undefined;
            const id = `${type} ${href ?? ''} ${user ?? ''}`;
            const before = open.get(id);
            if (before && before.to === text.length) {
                before.to += piece.length;
            } else {
                const next: Mark = { type, from: text.length, to: text.length + piece.length };
                if (href) next.href = href;
                if (user) next.user = user;
                open.set(id, next);
                marks.push(next);
            }
        }
        text += piece;
    });

    return marks.length > 0 ? { text, marks } : { text };
}

export function toNode(block: PostBlock): Node {
    switch (block.type) {
        case 'paragraph':
            return schema.node(
                'paragraph',
                { key: block.key, align: block.align ?? null },
                inline(block.text, block.marks),
            );
        case 'heading':
            return schema.node('heading', { key: block.key, level: block.level }, inline(block.text, block.marks));
        case 'quote':
            return schema.node(
                'quote',
                { key: block.key, source: block.source ?? '' },
                inline(block.text, block.marks),
            );
        case 'card':
            return schema.node('card', { key: block.key }, inline(block.text, block.marks));
        case 'list':
            return schema.node(
                'list',
                { key: block.key, style: block.style, start: block.start, continues: block.continues },
                (block.items.length > 0 ? block.items : [{ text: '', depth: 0, checked: false } as Item]).map((item) =>
                    schema.node('item', { depth: item.depth, checked: item.checked }, inline(item.text, item.marks)),
                ),
            );
        case 'code':
            return schema.node(
                'codeBlock',
                { key: block.key, language: block.language, lineNumbers: block.line_numbers },
                block.text ? [schema.text(block.text)] : [],
            );
        case 'divider':
            return schema.node('divider', { key: block.key });
        case 'poll': {
            const { type: _type, key, state: _state, ...poll } = block;

            return schema.node('poll', { key, poll });
        }
        case 'columns':
            return schema.node(
                'columns',
                { key: block.key, ratio: block.ratio, mobileOrder: block.mobile_order },
                block.columns.map((column) =>
                    schema.node(
                        'column',
                        null,
                        column.blocks.length > 0 ? column.blocks.map(toNode) : [schema.node('paragraph')],
                    ),
                ),
            );
        case 'image':
            return schema.node('image', {
                key: block.key,
                media: block.media,
                alt: block.alt,
                caption: block.caption ?? '',
                url: block.url,
                width: block.width,
                height: block.height,
                fullWidth: block.full_width ?? false,
            });
    }
}

/** Whether one can carry on writing after this block. */
export const writable = (node: Node) => node.isTextblock && node.type.name !== 'codeBlock';

/** The document always ends where one can write. */
export function toDoc(blocks: PostBlock[]): Node {
    const nodes = blocks.map(toNode);
    if (nodes.length === 0 || !writable(nodes[nodes.length - 1])) nodes.push(schema.node('paragraph'));

    return schema.node('doc', null, nodes);
}

export function toBlock(node: Node): PostBlock {
    const key = node.attrs.key as string;
    switch (node.type.name) {
        case 'heading':
            return { type: 'heading', key, level: node.attrs.level as 2 | 3, ...read(node) };
        case 'quote': {
            const source = node.attrs.source as string;

            return { type: 'quote', key, ...read(node), ...(source ? { source } : {}) };
        }
        case 'card':
            return { type: 'card', key, ...read(node) };
        case 'list': {
            const items: Item[] = [];
            node.forEach((item) =>
                items.push({
                    ...read(item),
                    depth: item.attrs.depth as number,
                    checked: item.attrs.checked as boolean,
                }),
            );

            return {
                type: 'list',
                key,
                style: node.attrs.style as 'bullet' | 'ordered' | 'check',
                start: node.attrs.start as number,
                continues: node.attrs.continues as boolean,
                items,
            };
        }
        case 'codeBlock':
            return {
                type: 'code',
                key,
                language: node.attrs.language as string,
                line_numbers: node.attrs.lineNumbers as boolean,
                text: node.textContent,
            };
        case 'divider':
            return { type: 'divider', key };
        case 'poll':
            return { type: 'poll', key, ...(node.attrs.poll as Omit<PollBlock, 'type' | 'key'>) };
        case 'columns': {
            const columns: { blocks: PostBlock[] }[] = [];
            node.forEach((column) => columns.push({ blocks: children(column).map(toBlock) }));
            const order = node.attrs.mobileOrder as number[];

            return {
                type: 'columns',
                key,
                ratio: node.attrs.ratio as 'even',
                mobile_order: order.length === columns.length ? order : columns.map((_, index) => index),
                columns,
            };
        }
        case 'image': {
            const { media, alt, caption, url, width, height, fullWidth } = node.attrs;

            return {
                type: 'image',
                key,
                media: media as number,
                alt: alt as string,
                caption: (caption as string) || null,
                url: url as string,
                width: width as number,
                height: height as number,
                full_width: fullWidth as boolean,
            };
        }
        default: {
            const align = node.attrs.align as 'center' | null;

            return { type: 'paragraph', key, ...read(node), ...(align ? { align } : {}) };
        }
    }
}

export function children(node: Node): Node[] {
    const found: Node[] = [];
    node.forEach((child) => found.push(child));

    return found;
}

/** Empty paragraphs at the end are room to write in, not part of the post. */
export function toBlocks(doc: Node): PostBlock[] {
    const nodes = children(doc);
    while (nodes.length > 0) {
        const last = nodes[nodes.length - 1];
        if (last.type.name !== 'paragraph' || last.content.size > 0) break;
        nodes.pop();
    }

    return nodes.map(toBlock);
}
