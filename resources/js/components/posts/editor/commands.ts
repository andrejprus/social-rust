/** What can be done to the text and to whole blocks. Every command is one step to undo. */

import { Fragment, type Node, type ResolvedPos } from 'prosemirror-model';
import { Selection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state';

import { visibleLength } from '../text';
import { emptyPoll } from '../poll';
import type { ListStyle, PollBlock } from '../types';
import { children } from './convert';
import { schema } from './schema';

/** Only a text up to this long can be centred. */
export const CENTERED_MAX = 200;
export const MAX_DEPTH = 3;

/** The block the position is in: a child of the post or of a column. */
export interface Place {
    node: Node;
    /** Where the block starts. */
    pos: number;
    depth: number;
    index: number;
    container: Node;
}

export function placeOf($pos: ResolvedPos): Place | null {
    for (let depth = $pos.depth; depth > 0; depth -= 1) {
        const container = $pos.node(depth - 1);
        if (container.type.name === 'doc' || container.type.name === 'column') {
            return { node: $pos.node(depth), pos: $pos.before(depth), depth, index: $pos.index(depth - 1), container };
        }
    }
    // An atom that is selected as a whole stands right after the position.
    const node = $pos.nodeAfter;
    const container = $pos.parent;
    if (node && (container.type.name === 'doc' || container.type.name === 'column')) {
        return { node, pos: $pos.pos, depth: $pos.depth + 1, index: $pos.index(), container };
    }

    return null;
}

/** Where each top-level block starts and ends. */
export function ranges(doc: Node): { from: number; to: number; node: Node }[] {
    const found: { from: number; to: number; node: Node }[] = [];
    doc.forEach((node, offset) => found.push({ from: offset, to: offset + node.nodeSize, node }));

    return found;
}

/** A block's content cut at its line breaks. */
function split(content: Fragment): Fragment[] {
    const found: Fragment[] = [];
    let start = 0;
    let offset = 0;
    content.forEach((child) => {
        const text = child.text ?? '';
        for (let at = text.indexOf('\n'); at >= 0; at = text.indexOf('\n', at + 1)) {
            found.push(content.cut(start, offset + at));
            start = offset + at + 1;
        }
        offset += child.nodeSize;
    });
    found.push(content.cut(start, content.size));

    return found;
}

function linesOf(node: Node): Fragment[] {
    if (node.type.name === 'list') return children(node).map((item) => item.content);
    if (node.isTextblock) return split(node.content);

    return [];
}

export type Target = 'paragraph' | 'heading2' | 'heading3' | 'quote' | 'card' | 'code' | ListStyle;

function built(target: Target, lines: Fragment[], key: string): Node[] {
    const plain = (line: Fragment) => line.textBetween(0, line.size, '\n');
    if (target === 'bullet' || target === 'ordered' || target === 'check') {
        return [
            schema.node(
                'list',
                { key, style: target },
                lines.map((line) => schema.node('item', null, line)),
            ),
        ];
    }
    if (target === 'code') {
        const text = lines.map(plain).join('\n');

        return [schema.node('codeBlock', { key }, text ? [schema.text(text)] : [])];
    }
    const [name, attrs] =
        target === 'heading2'
            ? ['heading', { level: 2 }]
            : target === 'heading3'
              ? ['heading', { level: 3 }]
              : [target, {}];

    // Each line becomes a block of its own; the first keeps the key.
    return lines.map((line, index) => schema.node(name, { ...attrs, key: index === 0 ? key : '' }, line));
}

export const targetOf = (node: Node): Target | null => {
    switch (node.type.name) {
        case 'heading':
            return node.attrs.level === 2 ? 'heading2' : 'heading3';
        case 'list':
            return node.attrs.style as ListStyle;
        case 'paragraph':
        case 'quote':
        case 'card':
            return node.type.name;
        case 'codeBlock':
            return 'code';
        default:
            return null;
    }
};

/**
 * Turns the blocks from `from` to `to`, which stand side by side, into `target`. Pictures,
 * dividers and columns stay as they are.
 */
export function convertRange(state: EditorState, from: number, to: number, target: Target): Transaction | null {
    const slice = state.doc.slice(from, to).content;
    const container = state.doc.resolve(from).parent;
    if (target === 'code' && container.type.name !== 'doc') return null;
    const found: Node[] = [];
    let lines: Fragment[] = [];
    let key = '';
    const listed = target === 'bullet' || target === 'ordered' || target === 'check' || target === 'code';
    const flush = () => {
        if (lines.length > 0) found.push(...built(target, lines, key));
        lines = [];
        key = '';
    };
    slice.forEach((node) => {
        const own = linesOf(node);
        if (own.length === 0) {
            flush();
            found.push(node);

            return;
        }
        key ||= node.attrs.key as string;
        lines.push(...own);
        if (!listed) flush();
    });
    flush();
    if (found.length === 0) return null;
    const tr = state.tr.replaceWith(from, to, found);

    return tr.setSelection(Selection.near(tr.doc.resolve(tr.mapping.map(to, -1)), -1)).scrollIntoView();
}

export const turnInto =
    (target: Target): Command =>
    (state, dispatch) => {
        const first = placeOf(state.selection.$from);
        const last = placeOf(state.selection.$to);
        if (!first) return false;
        const end = last && last.container === first.container ? last.pos + last.node.nodeSize : null;
        const tr = convertRange(state, first.pos, end ?? first.pos + first.node.nodeSize, target);
        if (!tr) return false;
        dispatch?.(tr);

        return true;
    };

/** Takes all formatting off the selection, or off the whole block at the caret. */
export const clearMarks: Command = (state, dispatch) => {
    const { from, to, empty, $from } = state.selection;
    const [start, end] = empty ? [$from.start(), $from.end()] : [from, to];
    const tr = state.tr;
    // A mention is who is meant, not how it looks: it stays.
    for (const type of Object.values(state.schema.marks)) {
        if (type.name !== 'mention') tr.removeMark(start, end, type);
    }
    dispatch?.(tr.setStoredMarks([]));

    return true;
};

export const insertSpace: Command = (state, dispatch) => {
    dispatch?.(state.tr.insertText('\u00a0').scrollIntoView());

    return true;
};

export const lineBreak: Command = (state, dispatch) => {
    if (!state.selection.$from.parent.isTextblock) return false;
    dispatch?.(state.tr.insertText('\n').scrollIntoView());

    return true;
};

export const canCenter = (node: Node) =>
    node.type.name === 'paragraph' && visibleLength(node.textContent) <= CENTERED_MAX;

export const toggleCenter: Command = (state, dispatch) => {
    const place = placeOf(state.selection.$from);
    if (!place || !canCenter(place.node)) return false;
    const align = place.node.attrs.align ? null : 'center';
    dispatch?.(state.tr.setNodeMarkup(place.pos, undefined, { ...place.node.attrs, align }));

    return true;
};

/** The list item the caret is in. */
function itemOf(state: EditorState) {
    const { $from } = state.selection;
    if ($from.parent.type.name !== 'item') return null;
    const depth = $from.depth;

    return { item: $from.parent, pos: $from.before(depth), index: $from.index(depth - 1), list: $from.node(depth - 1) };
}

/** A line can sit one step under the line above it, three steps at most. */
export const indent =
    (by: 1 | -1): Command =>
    (state, dispatch) => {
        const at = itemOf(state);
        if (!at) return false;
        const current = at.item.attrs.depth as number;
        const above = at.index > 0 ? (at.list.child(at.index - 1).attrs.depth as number) : -1;
        const depth = Math.max(0, Math.min(current + by, MAX_DEPTH, above + 1));
        if (depth !== current) dispatch?.(state.tr.setNodeMarkup(at.pos, undefined, { ...at.item.attrs, depth }));

        return true;
    };

export const toggleChecked: Command = (state, dispatch) => {
    const at = itemOf(state);
    if (!at || at.list.attrs.style !== 'check') return false;
    dispatch?.(state.tr.setNodeMarkup(at.pos, undefined, { ...at.item.attrs, checked: !at.item.attrs.checked }));

    return true;
};

/** Ends the list at this line: the line becomes a paragraph, the lines after stay listed. */
export const leaveList: Command = (state, dispatch) => {
    const at = itemOf(state);
    const place = at && placeOf(state.selection.$from);
    if (!at || !place) return false;
    const items = children(place.node);
    const parts: Node[] = [];
    if (at.index > 0) parts.push(place.node.copy(Fragment.from(items.slice(0, at.index))));
    const before = parts.reduce((size, node) => size + node.nodeSize, 0);
    parts.push(schema.node('paragraph', null, at.item.content));
    const rest = items.slice(at.index + 1);
    if (rest.length > 0) {
        parts.push(schema.node('list', { ...place.node.attrs, key: '', continues: false }, rest));
    }
    const tr = state.tr.replaceWith(place.pos, place.pos + place.node.nodeSize, parts);
    dispatch?.(tr.setSelection(TextSelection.create(tr.doc, place.pos + before + 1)).scrollIntoView());

    return true;
};

/** Enter in a list: a new line, or on an empty line one step out and then out of the list. */
export const listEnter: Command = (state, dispatch) => {
    const at = itemOf(state);
    if (!at) return false;
    if (at.item.content.size === 0) {
        return (at.item.attrs.depth as number) > 0 ? indent(-1)(state, dispatch) : leaveList(state, dispatch);
    }
    const attrs = { depth: at.item.attrs.depth, checked: false };
    dispatch?.(
        state.tr
            .deleteSelection()
            .split(state.tr.selection.from, 1, [{ type: at.item.type, attrs }])
            .scrollIntoView(),
    );

    return true;
};

export const listBackspace: Command = (state, dispatch) => {
    const at = itemOf(state);
    if (!at || !state.selection.empty || state.selection.$from.parentOffset > 0) return false;

    return (at.item.attrs.depth as number) > 0 ? indent(-1)(state, dispatch) : leaveList(state, dispatch);
};

/** Puts the top-level blocks `first` to `last` before the block that is now at `target`. */
export function moveBlocks(state: EditorState, first: number, last: number, target: number): Transaction | null {
    const found = ranges(state.doc);
    if (first < 0 || last >= found.length || target < 0 || target > found.length) return null;
    if (target >= first && target <= last + 1) return null;
    const from = found[first].from;
    const to = found[last].to;
    const moved = state.doc.slice(from, to).content;
    const at = target === found.length ? state.doc.content.size : found[target].from;
    const tr = state.tr.delete(from, to);
    tr.insert(tr.mapping.map(at), moved);

    return tr.scrollIntoView();
}

/** Alt and an arrow: the block at the caret changes places with its neighbour. */
export const moveCurrent =
    (up: boolean, moved?: (position: number, total: number) => void): Command =>
    (state, dispatch) => {
        const place = placeOf(state.selection.$from);
        if (!place) return false;
        const other = up ? place.index - 1 : place.index + 1;
        if (other < 0 || other >= place.container.childCount) return false;
        const size = place.container.child(other).nodeSize;
        const offset = state.selection.from - place.pos;
        const target = up ? place.pos - size : place.pos + size;
        const tr = state.tr.delete(place.pos, place.pos + place.node.nodeSize).insert(target, place.node);
        dispatch?.(tr.setSelection(Selection.near(tr.doc.resolve(target + offset))).scrollIntoView());
        if (dispatch) moved?.(other + 1, place.container.childCount);

        return true;
    };

const emptyColumn = (column: Node) =>
    column.childCount === 1 && column.firstChild!.type.name === 'paragraph' && column.firstChild!.content.size === 0;

/** Takes away columns that hold nothing; with fewer than two left, their blocks come out. */
export function tidy(tr: Transaction): Transaction {
    const found = ranges(tr.doc).reverse();
    for (const { from, to, node } of found) {
        if (node.type.name !== 'columns') continue;
        const kept = children(node).filter((column) => !emptyColumn(column));
        if (kept.length === node.childCount) continue;
        if (kept.length >= 2) {
            tr.replaceWith(from, to, schema.node('columns', { ...node.attrs, mobileOrder: [] }, kept));
        } else {
            tr.replaceWith(from, to, kept.flatMap(children));
        }
    }
    if (tr.doc.childCount === 0) tr.insert(0, schema.node('paragraph'));

    return tr;
}

export function removeBlocks(state: EditorState, first: number, last: number): Transaction {
    const found = ranges(state.doc);
    const tr = state.tr;
    if (first === 0 && last === found.length - 1) {
        tr.replaceWith(0, state.doc.content.size, schema.node('paragraph'));
    } else {
        tr.delete(found[first].from, found[last].to);
    }

    return tidy(tr).scrollIntoView();
}

/** The node with every key taken off, at every depth, so that each block gets one of its own. */
export function rekeyed(node: Node): Node {
    if (node.isText) return node;
    const inside = children(node).map(rekeyed);
    const attrs = 'key' in node.attrs ? { ...node.attrs, key: '' } : node.attrs;

    return node.type.create(attrs, Fragment.from(inside), node.marks);
}

/** The node without pictures: a picture stands in a post once, so a second copy has none. */
function withoutPictures(node: Node): Node | null {
    if (node.type.name === 'image') return null;
    if (node.isText) return node;
    // The answers of a copied poll come without their pictures, for the same reason.
    if (node.type.name === 'poll') {
        const poll = node.attrs.poll as Omit<PollBlock, 'type' | 'key'>;
        const options = poll.options.map(({ key, label }) => ({ key, label }));

        return node.type.create({ ...node.attrs, poll: { ...poll, options } });
    }
    const inside = children(node)
        .map(withoutPictures)
        .filter((child): child is Node => child !== null);
    if (node.type.name === 'column' && inside.length === 0) inside.push(schema.node('paragraph'));

    return node.type.create(node.attrs, Fragment.from(inside), node.marks);
}

/** A second copy of a block: keys of its own and no picture twice. */
export function fresh(node: Node): Node | null {
    const copy = withoutPictures(node);

    return copy && rekeyed(copy);
}

export function duplicateBlocks(state: EditorState, first: number, last: number): Transaction | null {
    const found = ranges(state.doc);
    const copies = found
        .slice(first, last + 1)
        .map(({ node }) => fresh(node))
        .filter((node): node is Node => node !== null);

    return copies.length > 0 ? state.tr.insert(found[last].to, copies).scrollIntoView() : null;
}

/**
 * Where a new block goes: at `at`, a place between blocks; else in place of an empty
 * paragraph, before or after the block at the caret, or between the two halves of a
 * paragraph cut at the caret.
 */
export function insertBlock(state: EditorState, block: Node, at?: number): Transaction | null {
    let tr = state.tr;
    if (at === undefined) {
        const place = placeOf(state.selection.$from);
        if (!place) return null;
        if (place.container.type.name === 'column' && !block.type.isInGroup('cell')) return null;
        const { node, pos } = place;
        const end = pos + node.nodeSize;
        const { $from } = state.selection;
        if (node.type.name === 'paragraph' && node.content.size === 0) {
            tr = tr.replaceWith(pos, end, block);
            at = pos;
        } else {
            if (!$from.parent.isTextblock || $from.parent !== node) at = end;
            else if ($from.parentOffset === 0) at = pos;
            else if ($from.parentOffset === node.content.size) at = end;
            else {
                tr = tr.split($from.pos);
                at = $from.pos + 1;
            }
            tr = tr.insert(at, block);
        }
    } else {
        tr = tr.insert(at, block);
    }
    // Into the new block where one can write, else just behind it.
    const inside = Selection.findFrom(tr.doc.resolve(at + 1), 1, true);
    if (inside && inside.from <= at + block.nodeSize) {
        tr = tr.setSelection(inside);
    } else {
        if (at + block.nodeSize >= tr.doc.resolve(at).end()) {
            tr = tr.insert(at + block.nodeSize, schema.node('paragraph'));
        }
        tr = tr.setSelection(Selection.near(tr.doc.resolve(at + block.nodeSize), 1));
    }

    return tr.scrollIntoView();
}

/** Where a picture that is still on its way belongs: beside the block named `key`. */
export interface PictureSpot {
    key: string;
    side: 'before' | 'after';
}

/**
 * The spot at the caret for a block that arrives later. A paragraph the caret is inside is cut
 * now, so that the spot lies between its two halves.
 */
export function pictureSpot(state: EditorState): { spot: PictureSpot; tr: Transaction | null } | null {
    const place = placeOf(state.selection.$from);
    if (!place) return null;
    const { node, pos } = place;
    const { $from } = state.selection;
    const key = node.attrs.key as string;
    const inText = $from.parent.isTextblock && $from.parent === node;
    if (inText && $from.parentOffset === 0 && node.content.size > 0) {
        return { spot: { key, side: 'before' }, tr: null };
    }
    const cut = inText && $from.parentOffset > 0 && $from.parentOffset < node.content.size;

    return {
        spot: { key, side: 'after' },
        tr: cut ? state.tr.split(pos + 1 + $from.parentOffset) : null,
    };
}

export type Insertable = Target | 'divider' | 'columns' | 'poll';

/** A new, empty block of one kind. */
export function emptyBlock(kind: Insertable): Node {
    if (kind === 'divider') return schema.node('divider');
    if (kind === 'poll') return schema.node('poll', { poll: emptyPoll() });
    if (kind === 'columns') {
        const column = () => schema.node('column', null, [schema.node('card')]);

        return schema.node('columns', null, [column(), column()]);
    }

    return built(kind, [Fragment.empty], '')[0];
}

/** Lays two or three blocks side by side, each in a column of its own. */
export function intoColumns(state: EditorState, first: number, last: number): Transaction | null {
    const found = ranges(state.doc).slice(first, last + 1);
    if (found.length < 2 || found.length > 3 || found.some(({ node }) => !node.type.isInGroup('cell'))) return null;
    const columns = found.map(({ node }) => schema.node('column', null, [node]));

    return state.tr
        .replaceWith(found[0].from, found[found.length - 1].to, schema.node('columns', null, columns))
        .scrollIntoView();
}

export function setColumnCount(state: EditorState, pos: number, count: number): Transaction | null {
    const node = state.doc.nodeAt(pos);
    if (!node || node.type.name !== 'columns' || count === node.childCount || count < 2 || count > 3) return null;
    const columns = children(node);
    if (count > columns.length) {
        columns.push(schema.node('column', null, [schema.node('card')]));
    } else {
        const extra = columns.pop()!;
        const last = columns.pop()!;
        columns.push(last.copy(last.content.append(extra.content)));
    }

    return state.tr.replaceWith(
        pos,
        pos + node.nodeSize,
        schema.node('columns', { ...node.attrs, mobileOrder: [] }, columns),
    );
}
