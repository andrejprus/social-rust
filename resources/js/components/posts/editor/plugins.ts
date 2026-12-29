/** What the editor does by itself: keys, marks over the text, block handles and input rules. */

import { InputRule, inputRules, textblockTypeInputRule } from 'prosemirror-inputrules';
import type { Node } from 'prosemirror-model';
import { Plugin, PluginKey, Selection, type EditorState, type Transaction } from 'prosemirror-state';
import { Decoration, DecorationSet } from 'prosemirror-view';

import { freshKey } from '../blocks';
import { highlight } from '../highlight';
import { convertRange, emptyBlock, insertBlock, placeOf, ranges, type Target } from './commands';
import { writable } from './convert';
import { schema } from './schema';

/**
 * Every block keeps a key of its own for as long as it lives. A block cut in two, or pasted
 * from elsewhere, gets a new one; of two halves the one with the words keeps the old.
 */
export function keys(fresh: () => string = freshKey): Plugin {
    return new Plugin({
        appendTransaction(transactions, _before, state) {
            if (!transactions.some((tr) => tr.docChanged) && transactions.length > 0) return null;

            return keyed(state, fresh);
        },
    });
}

export function keyed(state: EditorState, fresh: () => string = freshKey): Transaction | null {
    const last = state.doc.lastChild;
    const room = last && !writable(last) ? state.tr.insert(state.doc.content.size, schema.node('paragraph')) : null;
    const found: { node: Node; pos: number }[] = [];
    (room?.doc ?? state.doc).descendants((node, pos) => {
        if ('key' in node.attrs) found.push({ node, pos });

        return !node.isTextblock;
    });
    const owner = new Map<string, number>();
    for (const [index, { node }] of found.entries()) {
        const key = node.attrs.key as string;
        const holder = owner.get(key);
        const empty = holder !== undefined && found[holder].node.content.size === 0;
        if (key && (holder === undefined || (empty && node.content.size > 0))) owner.set(key, index);
    }
    let tr: Transaction | null = room;
    for (const [index, { node, pos }] of found.entries()) {
        if (owner.get(node.attrs.key as string) === index) continue;
        tr ??= state.tr;
        tr.setNodeMarkup(pos, undefined, { ...node.attrs, key: fresh() });
    }

    tr = numbered(state, tr);

    return tr && tr.setMeta('addToHistory', false);
}

/** A list that continues the numbering takes its first number from the lists before it. */
function numbered(state: EditorState, tr: Transaction | null): Transaction | null {
    let next = 1;
    let changed = tr;
    (tr?.doc ?? state.doc).descendants((node, pos) => {
        if (node.type.name !== 'list' || node.attrs.style !== 'ordered') return !node.isTextblock;
        const start = node.attrs.continues ? next : (node.attrs.start as number);
        if (start !== node.attrs.start) {
            changed ??= state.tr;
            changed.setNodeMarkup(pos, undefined, { ...node.attrs, start });
        }
        next = start;
        node.forEach((item) => {
            if (item.attrs.depth === 0) next += 1;
        });

        return false;
    });

    return changed;
}

let segmenter: Intl.Segmenter | undefined;

/** The characters past the limit, in reading order. */
function beyond(doc: Node, max: number): Decoration[] {
    segmenter ??= new Intl.Segmenter();
    const marked: Decoration[] = [];
    let count = 0;
    doc.descendants((node, pos) => {
        if (!node.isTextblock) return true;
        for (const { index, segment } of segmenter!.segment(node.textContent)) {
            count += 1;
            if (count > max) {
                marked.push(Decoration.inline(pos + 1 + index, pos + 1 + node.content.size, { class: 'over-limit' }));
                count += [...segmenter!.segment(node.textContent.slice(index + segment.length))].length;
                break;
            }
        }

        return false;
    });

    return marked;
}

/** Colours of code and the numbers of its lines, drawn over the text and no part of it. */
function code(doc: Node): Decoration[] {
    const found: Decoration[] = [];
    doc.descendants((node, pos) => {
        if (node.type.name !== 'codeBlock') return !node.isTextblock;
        const text = node.textContent;
        let at = pos + 1;
        for (const token of highlight(text, node.attrs.language as string)) {
            if (token.className) {
                found.push(Decoration.inline(at, at + token.text.length, { class: token.className }));
            }
            at += token.text.length;
        }
        if (node.attrs.lineNumbers) {
            let offset = 0;
            for (const [index, line] of text.split('\n').entries()) {
                const number = index + 1;
                found.push(
                    Decoration.widget(
                        pos + 1 + offset,
                        () => {
                            const mark = document.createElement('span');
                            mark.className = 'editor-line-number';
                            mark.dataset.line = String(number);
                            mark.contentEditable = 'false';

                            return mark;
                        },
                        { side: -1, key: `line-${node.attrs.key as string}-${number}`, ignoreSelection: true },
                    ),
                );
                offset += line.length + 1;
            }
        }

        return false;
    });

    return found;
}

export function marking(max: number): Plugin {
    return new Plugin({
        props: {
            decorations: (state) => DecorationSet.create(state.doc, [...code(state.doc), ...beyond(state.doc, max)]),
        },
    });
}

/** Blocks chosen as a whole, and where a dragged block would land. */
export interface Chosen {
    anchor: number | null;
    head: number | null;
    drop: number | null;
}

export const chosenKey = new PluginKey<Chosen>('chosen-blocks');

export function chosen(state: EditorState): { first: number; last: number } | null {
    const at = chosenKey.getState(state);
    if (!at || at.anchor === null || at.head === null) return null;
    const last = state.doc.childCount - 1;

    return { first: Math.min(at.anchor, at.head, last), last: Math.min(Math.max(at.anchor, at.head), last) };
}

export const choose = (state: EditorState, next: Partial<Chosen>) => state.tr.setMeta(chosenKey, next);

/** A handle before every block, a tint on the chosen ones and a line where a drop would go. */
export function blockTools(handle: (index: number, total: number) => HTMLElement): Plugin<Chosen> {
    return new Plugin<Chosen>({
        key: chosenKey,
        state: {
            init: () => ({ anchor: null, head: null, drop: null }),
            apply(tr, value) {
                const set = tr.getMeta(chosenKey) as Partial<Chosen> | undefined;
                if (set) return { ...value, ...set };
                // Writing or clicking into the text ends the choice of blocks.
                if (tr.docChanged || tr.selectionSet) return { anchor: null, head: null, drop: null };

                return value;
            },
        },
        props: {
            decorations(state) {
                const found: Decoration[] = [];
                const range = chosen(state);
                const drop = chosenKey.getState(state)?.drop ?? null;
                const blocks = ranges(state.doc);
                const line = (at: number, position: number) =>
                    Decoration.widget(
                        position,
                        () => {
                            const bar = document.createElement('div');
                            bar.className = 'drop-line';
                            bar.contentEditable = 'false';

                            return bar;
                        },
                        { side: -2, key: `drop-${at}`, ignoreSelection: true },
                    );
                blocks.forEach(({ from, to }, index) => {
                    if (drop === index) found.push(line(index, from));
                    found.push(
                        Decoration.widget(from, () => handle(index, blocks.length), {
                            side: -1,
                            key: `handle-${index}-${blocks.length}`,
                            ignoreSelection: true,
                            stopEvent: () => true,
                        }),
                    );
                    if (range && index >= range.first && index <= range.last) {
                        found.push(Decoration.node(from, to, { class: 'block-chosen' }));
                    }
                });
                if (drop === blocks.length) found.push(line(drop, state.doc.content.size));

                return DecorationSet.create(state.doc, found);
            },
        },
    });
}

/** Nothing is rewritten inside code, a block or a word of it. */
const outsideCode = { inCodeMark: false };

/** "- " starts a list, "## " a heading, "---" a divider. Code takes what is typed as it is. */
export function typing(): Plugin {
    const list = (pattern: RegExp, target: Target, start?: (match: RegExpMatchArray) => number) =>
        new InputRule(
            pattern,
            (state, match, from, to) => {
                const place = placeOf(state.doc.resolve(from));
                if (!place || place.node.type.name !== 'paragraph') return null;
                const cut = state.tr.delete(from, to);
                const next = convertRange(
                    state.apply(cut),
                    place.pos,
                    place.pos + cut.doc.nodeAt(place.pos)!.nodeSize,
                    target,
                );
                if (!next) return null;
                for (const step of next.steps) cut.step(step);
                if (start) {
                    cut.setNodeMarkup(place.pos, undefined, {
                        ...cut.doc.nodeAt(place.pos)!.attrs,
                        start: start(match),
                    });
                }

                return cut.setSelection(Selection.near(cut.doc.resolve(place.pos + 1), 1));
            },
            outsideCode,
        );

    return inputRules({
        rules: [
            list(/^[-*] $/, 'bullet'),
            list(/^(\d{1,4})[.)] $/, 'ordered', (match) => Number(match[1])),
            list(/^\[ ?\] $/, 'check'),
            textblockTypeInputRule(/^## $/, schema.nodes.heading, { level: 2 }),
            textblockTypeInputRule(/^### $/, schema.nodes.heading, { level: 3 }),
            textblockTypeInputRule(/^> $/, schema.nodes.quote),
            textblockTypeInputRule(/^```$/, schema.nodes.codeBlock),
            new InputRule(
                /^---$/,
                (state, _match, from, to) => {
                    const cut = state.tr.delete(from, to);
                    const next = insertBlock(state.apply(cut), emptyBlock('divider'));
                    if (!next) return null;
                    for (const step of next.steps) cut.step(step);

                    return cut.setSelection(Selection.near(cut.doc.resolve(next.selection.from), 1));
                },
                outsideCode,
            ),
        ],
    });
}
