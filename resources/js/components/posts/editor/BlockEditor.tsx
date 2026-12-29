import { WhenMounted } from '@inertiajs/react';
import { baseKeymap, chainCommands, exitCode, toggleMark } from 'prosemirror-commands';
import { history, redo, undo } from 'prosemirror-history';
import { undoInputRule } from 'prosemirror-inputrules';
import { keymap } from 'prosemirror-keymap';
import { DOMParser, Slice, type Node } from 'prosemirror-model';
import { EditorState, TextSelection, type Command, type Transaction } from 'prosemirror-state';
import { EditorView } from 'prosemirror-view';
import { useEffect, useId, useRef, useState } from 'react';

import { useT, type Key } from '../../../lib/i18n';
import { AppIcon, type IconName } from '../../AppIcon';
import { Dialog } from '../../Dialog';
import { ClearButton, errorId, FieldShell } from '../../FieldShell';
import { IconButton } from '../../IconButton';
import { Skeleton } from '../../Loading';
import { Select } from '../../Select';
import { Button } from '../../ui';
import { mapPictures, mediaOf, picturesOf, plainText } from '../blocks';
import { MentionNotes } from '../MentionNotes';
import { PostBody } from '../PostBody';
import type { PostBlock } from '../types';
import { BlockOptions } from './BlockOptions';
import { BlockPalette } from './BlockPalette';
import {
    canCenter,
    clearMarks,
    convertRange,
    duplicateBlocks,
    emptyBlock,
    indent,
    insertBlock,
    insertSpace,
    intoColumns,
    lineBreak,
    listBackspace,
    listEnter,
    moveBlocks,
    moveCurrent,
    pictureSpot,
    placeOf,
    ranges,
    rekeyed,
    removeBlocks,
    targetOf,
    toggleCenter,
    turnInto,
    type PictureSpot,
    type Target,
} from './commands';
import { children, toBlock, toBlocks, toDoc, toNode } from './convert';
import { mentionAt, wholeMentions } from './mentions';
import { MentionSuggest, type Suggestion } from './MentionSuggest';
import { defaultRules, offered, type BlockRules, type Choosable } from './palette';
import { cleanHtml, fromPlainText, tabsToIndent, withoutHeld, type Lost } from './paste';
import { blockTools, choose, chosen, chosenKey, keyed, keys, marking, typing } from './plugins';
import { ownPicture, safeHref, schema } from './schema';

/** Blocks on the clipboard keep their structure under this type. */
export const BLOCKS_MIME = 'application/x-socialrust-blocks';

// Also kept here, for a browser that lets a button put only plain text on the clipboard.
let copied: { plain: string; blocks: PostBlock[] } | null = null;

/** A node from the clipboard, without addresses that are not ours to follow or to load. */
function trusted(node: Node): Node | null {
    if (node.isText) {
        return node.mark(node.marks.filter((mark) => mark.type.name !== 'link' || safeHref(mark.attrs.href as string)));
    }
    if (node.type.name === 'image' && !ownPicture(node.attrs.url as string)) return null;
    let attrs = node.attrs;
    if (node.type.name === 'poll') {
        const poll = node.attrs.poll as { options: { url?: string }[] };
        const options = poll.options.map((option) => ({ ...option, url: ownPicture(option.url ?? null) ?? undefined }));
        attrs = { ...attrs, poll: { ...poll, options } };
    }
    const inside = children(node)
        .map(trusted)
        .filter((child): child is Node => child !== null);

    return node.type.create(attrs, inside, node.marks);
}

/** The blocks another tab or an earlier page put on the clipboard; nothing if unreadable. */
export function readBlocks(json: string): PostBlock[] | null {
    try {
        const blocks = (JSON.parse(json) as PostBlock[])
            .map((block) => trusted(toNode(block)))
            .filter((node): node is Node => node !== null);
        schema.node('doc', null, blocks).check();

        return blocks.map(toBlock);
    } catch {
        return null;
    }
}

const styles: [Target, IconName][] = [
    ['paragraph', 'paragraph'],
    ['heading2', 'heading'],
    ['heading3', 'heading'],
    ['quote', 'quote'],
    ['bullet', 'list'],
    ['ordered', 'list-numbers'],
    ['check', 'list-check'],
    ['code', 'code-block'],
    ['card', 'card'],
];

const toggles: [string, IconName, string][] = [
    ['bold', 'bold', 'Mod-b'],
    ['italic', 'italic', 'Mod-i'],
    ['strike', 'strike', 'Mod-Shift-x'],
    ['highlight', 'highlight', 'Mod-Shift-h'],
    ['code', 'inline-code', 'Mod-e'],
];

const active = (state: EditorState, name: string) => {
    const mark = schema.marks[name];
    const { from, to, empty, $from } = state.selection;

    return empty ? !!mark.isInSet(state.storedMarks ?? $from.marks()) : state.doc.rangeHasMark(from, to, mark);
};

/** Blocks from the clipboard, with keys of their own and no picture twice. */
function pasted(blocks: PostBlock[], doc: Node): Node[] {
    const held = new Set(picturesOf(toBlocks(doc)).map((picture) => picture.media));
    const unseen = mapPictures(blocks, (picture) => (held.has(picture.media) ? null : picture));

    return unseen.map((block) => rekeyed(toNode(block)));
}

/** What a piece of the clipboard looks like as blocks, to show it. */
function shown(slice: Slice): PostBlock[] {
    const nodes: Node[] = [];
    let loose: Node[] = [];
    const flush = () => {
        if (loose.length > 0) nodes.push(schema.node('paragraph', null, loose));
        loose = [];
    };
    slice.content.forEach((node) => {
        if (node.isInline) loose.push(node);
        else {
            flush();
            nodes.push(node);
        }
    });
    flush();

    return nodes.map((node, index) => ({ ...toBlock(node), key: `pasted-${index}` }));
}

interface Loss {
    lost: Lost[];
    before: string;
    after: PostBlock[];
}

export interface BlockEditorProps {
    value: PostBlock[];
    onChange: (blocks: PostBlock[]) => void;
    /** The most characters a post holds; those past it are marked. */
    max: number;
    error?: string;
    describedBy?: string;
    /** Kinds of block the author uses most, first. */
    frequent?: string[];
    rules?: BlockRules;
    /** Offers a picture in the palette; the page takes one and puts it at the spot. */
    onPicture?: (spot: PictureSpot | null) => void;
    /** Set to the writing area, to move the focus there. */
    inputRef: React.RefObject<HTMLElement | null>;
}

/**
 * The writing area: blocks of text one can format, order, pick and put in. It exists in the
 * browser alone, so the server draws its placeholder.
 */
export function BlockEditor(props: BlockEditorProps) {
    const t = useT();
    const id = useId();

    return (
        <WhenMounted
            fallback={
                <FieldShell id={id} label={t('posts.text')}>
                    <Skeleton shape="post" />
                </FieldShell>
            }
        >
            <Writing {...props} />
        </WhenMounted>
    );
}

function Writing({
    value,
    onChange,
    max,
    error,
    describedBy,
    frequent = [],
    rules = defaultRules,
    onPicture,
    inputRef,
}: BlockEditorProps) {
    const t = useT();
    const id = useId();
    const host = useRef<HTMLDivElement>(null);
    const surface = useRef<HTMLDivElement>(null);
    const grip = useRef<HTMLSpanElement>(null);
    const view = useRef<EditorView | null>(null);
    const [state, setState] = useState<EditorState | null>(null);
    // `beside` names the chosen block a new one goes above or below; else it goes at the caret.
    const [palette, setPalette] = useState<{ slash: boolean; beside?: PictureSpot } | null>(null);
    const [said, setSaid] = useState('');
    const [loss, setLoss] = useState<Loss | null>(null);
    const [compare, setCompare] = useState(false);
    const [focused, setFocused] = useState(false);
    // The "@" whose suggestions were closed with Escape.
    const [dismissed, setDismissed] = useState<number | null>(null);
    const suggestKeys = useRef<((key: string) => boolean) | null>(null);

    // What the editor itself last reported, to tell it from a change made outside.
    const emitted = useRef(value);
    const latest = useRef({ value, onChange, t, error, describedBy, max });
    latest.current = { value, onChange, t, error, describedBy, max };
    const released = useRef(false);
    // What the last paste lost, and the plain text it came with.
    const clipboard = useRef<Lost[] | null>(null);
    const source = useRef('');

    const announce = (key: Key, values?: Record<string, string | number>) => setSaid(t(key, values));
    const moved = (position: number, total: number) => announce('block.moved', { position, total });

    const attributes = (current: EditorState) => {
        const { error: problem, describedBy: described, t: say } = latest.current;
        const empty = current.doc.childCount === 1 && current.doc.firstChild!.content.size === 0;

        return {
            id: `${id}-text`,
            role: 'textbox',
            'aria-multiline': 'true',
            'aria-label': say('posts.text'),
            'aria-describedby': [problem ? errorId(`${id}-text`) : '', described ?? ''].join(' ').trim(),
            'aria-invalid': problem ? 'true' : 'false',
            'data-placeholder': say('block.placeholder'),
            class: empty ? 'editor-content editor-empty' : 'editor-content',
        };
    };

    const run = (command: Command) => {
        const current = view.current;
        if (!current) return;
        command(current.state, current.dispatch, current);
        current.focus();
    };
    const apply = (tr: Transaction | null) => {
        if (tr) view.current?.dispatch(tr);
    };

    useEffect(() => {
        const handle = (index: number, total: number) => {
            const button = document.createElement('button');
            button.type = 'button';
            button.className = 'block-handle';
            button.contentEditable = 'false';
            button.dataset.index = String(index);
            button.setAttribute('aria-label', latest.current.t('block.handle', { position: index + 1, total }));
            const icon = grip.current?.firstElementChild?.cloneNode(true);
            if (icon) button.append(icon);

            return button;
        };
        const tab =
            (by: 1 | -1): Command =>
            (current, dispatch) =>
                !released.current && indent(by)(current, dispatch);
        const split: Command = (current, dispatch) => {
            // An empty quote, card or heading gives way to a paragraph.
            const { $from } = current.selection;
            const kind = $from.parent.type.name;
            if (!['quote', 'card', 'heading'].includes(kind) || $from.parent.content.size > 0) return false;

            return turnInto('paragraph')(current, dispatch);
        };
        const plugins = [
            wholeMentions(),
            keys(),
            typing(),
            keymap({
                'Mod-z': undo,
                'Shift-Mod-z': redo,
                'Mod-y': redo,
                ...Object.fromEntries(toggles.map(([mark, , shortcut]) => [shortcut, toggleMark(schema.marks[mark])])),
                'Mod-\\': clearMarks,
                'Mod-Shift-Space': insertSpace,
                'Shift-Enter': lineBreak,
                'Mod-Enter': exitCode,
                Enter: chainCommands(listEnter, split),
                Backspace: chainCommands(undoInputRule, listBackspace),
                Tab: tab(1),
                'Shift-Tab': tab(-1),
                'Alt-ArrowUp': moveCurrent(true, moved),
                'Alt-ArrowDown': moveCurrent(false, moved),
            }),
            keymap(baseKeymap),
            history(),
            marking(latest.current.max),
            blockTools(handle),
        ];
        let start = EditorState.create({ doc: toDoc(latest.current.value), plugins });
        const assigned = keyed(start);
        if (assigned) start = start.apply(assigned);

        const editor = new EditorView(host.current!, {
            state: start,
            attributes,
            scrollMargin: { top: 80, bottom: 96, left: 0, right: 0 },
            scrollThreshold: { top: 80, bottom: 96, left: 0, right: 0 },
            dispatchTransaction(tr) {
                const next = editor.state.apply(tr);
                editor.updateState(next);
                setState(next);
                if (!tr.docChanged || tr.getMeta('external')) return;
                const blocks = toBlocks(next.doc);
                emitted.current = blocks;
                latest.current.onChange(blocks);
            },
            handleKeyDown(_view, event) {
                if (!event.shiftKey && !event.isComposing && suggestKeys.current?.(event.key)) {
                    event.preventDefault();
                    event.stopPropagation();

                    return true;
                }
                if (event.key === 'Escape') released.current = true;
                else if (!['Tab', 'Shift'].includes(event.key)) released.current = false;

                return false;
            },
            handleTextInput(current, from, _to, text) {
                if (text !== '/') return false;
                const $from = current.state.doc.resolve(from);
                const before = $from.parent.textContent.slice(0, $from.parentOffset);
                if ($from.parent.type.spec.code || !/(^|\s)$/.test(before)) return false;
                setPalette({ slash: true });

                return true;
            },
            handleDOMEvents: {
                focus() {
                    setFocused(true);

                    return false;
                },
                blur() {
                    setFocused(false);

                    return false;
                },
                paste(_current, event) {
                    source.current = event.clipboardData?.getData('text/plain') ?? '';

                    return false;
                },
                // The box in front of a checklist line.
                mousedown(current, event) {
                    const line = (event.target as HTMLElement).closest?.('.post-list-check > li');
                    if (!line || event.offsetX > 28 || event.target !== line) return false;
                    const $at = current.state.doc.resolve(current.posAtDOM(line, 0));
                    if ($at.parent.type.name !== 'item') return false;
                    event.preventDefault();
                    const attrs = { ...$at.parent.attrs, checked: !$at.parent.attrs.checked };
                    current.dispatch(current.state.tr.setNodeMarkup($at.before(), undefined, attrs));

                    return true;
                },
            },
            transformPastedHTML(html) {
                const cleaned = cleanHtml(html);
                // A copy made in this editor loses nothing worth saying.
                clipboard.current = html.includes('data-pm-slice') ? null : cleaned.lost;

                return cleaned.html;
            },
            // Code is kept as written, tabs and all.
            transformPastedText: (text, _plain, current) =>
                current.state.selection.$from.parent.type.spec.code ? text : tabsToIndent(text),
            clipboardTextParser: (text) => fromPlainText(text),
            transformPasted(slice, current) {
                const lost = clipboard.current;
                clipboard.current = null;
                setLoss(lost && lost.length > 0 ? { lost, before: source.current, after: shown(slice) } : null);
                // A block being dragged is still where it was: it only moves.
                if (current.dragging) return slice;
                const held = new Set(mediaOf(toBlocks(current.state.doc)));
                // What the paste replaces no longer holds its pictures.
                const { from, to } = current.state.selection;
                current.state.doc.nodesBetween(from, to, (node, pos) => {
                    if (node.type.name === 'image' && pos >= from && pos + node.nodeSize <= to) {
                        held.delete(node.attrs.media as number);
                    }
                });
                const content = withoutHeld(slice.content, held);
                if (content.eq(slice.content)) return slice;
                announce('block.pictures_not_doubled');

                return new Slice(content, slice.openStart, slice.openEnd);
            },
        });
        view.current = editor;
        inputRef.current = editor.dom;
        setState(editor.state);

        // The keyboard shrinks the visible part of the page without changing the layout.
        const reveal = () => {
            if (editor.hasFocus()) editor.dispatch(editor.state.tr.scrollIntoView());
        };
        window.visualViewport?.addEventListener('resize', reveal);

        return () => {
            window.visualViewport?.removeEventListener('resize', reveal);
            editor.destroy();
            view.current = null;
            inputRef.current = null;
        };
        // The editor lives as long as the component; changes reach it below.
    }, []);

    // A change from outside replaces only the part that differs, so the caret stays put.
    useEffect(() => {
        const current = view.current;
        if (!current || value === emitted.current) return;
        emitted.current = value;
        const { doc } = current.state;
        const next = toDoc(value);
        const start = doc.content.findDiffStart(next.content);
        if (start === null) return;
        let { a, b } = doc.content.findDiffEnd(next.content)!;
        const overlap = start - Math.min(a, b);
        if (overlap > 0) {
            a += overlap;
            b += overlap;
        }
        current.dispatch(current.state.tr.replace(start, a, next.slice(start, b)).setMeta('external', true));
    }, [value]);

    useEffect(() => {
        // Handed over again, so that it is read again.
        view.current?.setProps({ attributes });
    }, [error, describedBy]);

    // Blocks chosen as a whole are copied, cut and replaced as a whole.
    useEffect(() => {
        const element = surface.current!;
        const taken = (event: ClipboardEvent, cut: boolean) => {
            const current = view.current;
            const range = current && chosen(current.state);
            if (!current || !range || !event.clipboardData) return;
            const blocks = toBlocks(current.state.doc).slice(range.first, range.last + 1);
            event.preventDefault();
            event.stopPropagation();
            event.clipboardData.setData(BLOCKS_MIME, JSON.stringify(blocks));
            event.clipboardData.setData('text/plain', plainText(blocks));
            copied = { plain: plainText(blocks), blocks };
            if (cut) current.dispatch(removeBlocks(current.state, range.first, range.last));
        };
        const copy = (event: ClipboardEvent) => taken(event, false);
        const cut = (event: ClipboardEvent) => taken(event, true);
        const paste = (event: ClipboardEvent) => {
            const current = view.current;
            const data = event.clipboardData;
            if (!current || !data) return;
            const range = chosen(current.state);
            const text = data.getData('text/plain');
            // What came with the clipboard counts first; the copy kept here only stands in for
            // it, and only for the very words it was made with.
            const carried =
                readBlocks(data.getData(BLOCKS_MIME)) ??
                (copied && text !== '' && text === copied.plain ? copied.blocks : null);
            if (!carried && !range) return;
            event.preventDefault();
            event.stopPropagation();
            let nodes: Node[];
            if (carried) {
                nodes = pasted(carried, current.state.doc);
            } else if (data.getData('text/html')) {
                const cleaned = cleanHtml(data.getData('text/html')).html;
                const body = new window.DOMParser().parseFromString(cleaned, 'text/html').body;
                nodes = [];
                DOMParser.fromSchema(schema)
                    .parse(body)
                    .forEach((node) => nodes.push(node));
            } else {
                nodes = [];
                fromPlainText(text).content.forEach((node) => nodes.push(node));
            }
            if (nodes.length === 0) return;
            const found = ranges(current.state.doc);
            let tr: Transaction;
            if (range) {
                tr = current.state.tr.replaceWith(found[range.first].from, found[range.last].to, nodes);
            } else {
                const place = placeOf(current.state.selection.$from);
                const at = place ? place.pos + place.node.nodeSize : current.state.doc.content.size;
                tr = current.state.tr.insert(at, nodes);
            }
            current.dispatch(tr.scrollIntoView());
        };
        element.addEventListener('copy', copy, true);
        element.addEventListener('cut', cut, true);
        element.addEventListener('paste', paste, true);

        return () => {
            element.removeEventListener('copy', copy, true);
            element.removeEventListener('cut', cut, true);
            element.removeEventListener('paste', paste, true);
        };
    }, []);

    const focusHandle = (index: number) =>
        window.requestAnimationFrame(() =>
            host.current?.querySelector<HTMLElement>(`.block-handle[data-index="${index}"]`)?.focus(),
        );

    /** Moves the chosen blocks, or the one at `index`, one step. */
    const step = (index: number, up: boolean, refocus: boolean) => {
        const current = view.current!;
        const range = chosen(current.state);
        const [first, last] =
            range && index >= range.first && index <= range.last ? [range.first, range.last] : [index, index];
        const tr = moveBlocks(current.state, first, last, up ? first - 1 : last + 2);
        if (!tr) return;
        const to = up ? first - 1 : first + 1;
        if (range) tr.setMeta(chosenKey, { anchor: to, head: to + (last - first) });
        current.dispatch(tr);
        moved(to + 1, current.state.doc.childCount);
        if (refocus) focusHandle(up ? index - 1 : index + 1);
    };

    const pick = (index: number, extend: boolean) => {
        const current = view.current!;
        const at = chosenKey.getState(current.state)!;
        const anchor = extend && at.anchor !== null ? at.anchor : index;
        current.dispatch(choose(current.state, { anchor, head: index }));
        announce('block.chosen', { count: Math.abs(index - anchor) + 1 });
    };

    // Handles: a click chooses, a drag moves, the arrows move or extend.
    useEffect(() => {
        const element = host.current!;
        let stop: (() => void) | null = null;
        const indexOf = (target: EventTarget | null) => {
            const button = (target as HTMLElement | null)?.closest?.('.block-handle') as HTMLElement | null;

            return button ? Number(button.dataset.index) : null;
        };
        const down = (event: PointerEvent) => {
            const index = indexOf(event.target);
            if (index === null || event.button !== 0) return;
            event.preventDefault();
            const from = { x: event.clientX, y: event.clientY };
            let pointer = event.clientY;
            let dragging = false;
            let frame = 0;
            const current = view.current!;
            // What scrolls: the full screen composer, else the page.
            let scroller: HTMLElement | null = element.parentElement;
            while (scroller && !/(auto|scroll)/.test(getComputedStyle(scroller).overflowY)) {
                scroller = scroller.parentElement;
            }
            const target = () => {
                const found = ranges(current.state.doc);
                const at = found.findIndex(({ from: start }) => {
                    const box = (current.nodeDOM(start) as HTMLElement | null)?.getBoundingClientRect();

                    return box !== undefined && pointer < box.top + box.height / 2;
                });

                return at < 0 ? found.length : at;
            };
            const show = () => {
                const drop = target();
                if (chosenKey.getState(current.state)!.drop !== drop) {
                    current.dispatch(choose(current.state, { drop }));
                }
            };
            // The page follows the pointer near its edges.
            const follow = () => {
                const edge = 72;
                const by = pointer < edge ? -12 : pointer > window.innerHeight - edge ? 12 : 0;
                if (by !== 0) {
                    (scroller ?? window).scrollBy(0, by);
                    show();
                }
                frame = window.requestAnimationFrame(follow);
            };
            const move = (next: PointerEvent) => {
                pointer = next.clientY;
                if (!dragging && Math.hypot(next.clientX - from.x, next.clientY - from.y) > 5) {
                    dragging = true;
                    frame = window.requestAnimationFrame(follow);
                }
                if (dragging) show();
            };
            const end = () => {
                window.cancelAnimationFrame(frame);
                window.removeEventListener('pointermove', move);
                window.removeEventListener('pointerup', up);
                window.removeEventListener('pointercancel', cancel);
                window.removeEventListener('keydown', key, true);
                stop = null;
            };
            const cancel = () => {
                end();
                if (!dragging) return;
                current.dispatch(choose(current.state, { drop: null }));
                announce('block.move_cancelled');
            };
            const up = (last: PointerEvent) => {
                end();
                if (!dragging) {
                    pick(index, last.shiftKey);
                    focusHandle(index);

                    return;
                }
                const drop = target();
                const range = chosen(current.state);
                const [first, final] =
                    range && index >= range.first && index <= range.last ? [range.first, range.last] : [index, index];
                const tr = moveBlocks(current.state, first, final, drop);
                if (!tr) {
                    current.dispatch(choose(current.state, { drop: null }));

                    return;
                }
                current.dispatch(tr);
                moved((drop > first ? drop - (final - first + 1) : drop) + 1, current.state.doc.childCount);
            };
            const key = (pressed: KeyboardEvent) => {
                if (pressed.key !== 'Escape') return;
                pressed.preventDefault();
                pressed.stopPropagation();
                cancel();
            };
            window.addEventListener('pointermove', move);
            window.addEventListener('pointerup', up);
            window.addEventListener('pointercancel', cancel);
            window.addEventListener('keydown', key, true);
            stop = end;
        };
        const pressed = (event: KeyboardEvent) => {
            const index = indexOf(event.target);
            if (index === null) return;
            const current = view.current!;
            if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
                event.preventDefault();
                const up = event.key === 'ArrowUp';
                if (!event.shiftKey) return step(index, up, true);
                const at = chosenKey.getState(current.state)!;
                const head = (at.head ?? index) + (up ? -1 : 1);
                if (head < 0 || head >= current.state.doc.childCount) return;
                if (at.anchor === null) current.dispatch(choose(current.state, { anchor: index }));
                pick(head, true);
                focusHandle(head);
            }
            if (event.key === 'Escape') {
                event.stopPropagation();
                current.dispatch(choose(current.state, { anchor: null, head: null }));
            }
            if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                pick(index, event.shiftKey);
                focusHandle(index);
            }
        };
        element.addEventListener('pointerdown', down);
        element.addEventListener('keydown', pressed);

        return () => {
            stop?.();
            element.removeEventListener('pointerdown', down);
            element.removeEventListener('keydown', pressed);
        };
    }, []);

    const closePalette = () => {
        // A slash that opened nothing stays in the text.
        if (palette?.slash) apply(view.current!.state.tr.insertText('/'));
        setPalette(null);
        view.current?.focus();
    };

    /** The place between blocks next to the chosen one, if a chosen one was named. */
    const besides = (beside: PictureSpot) => {
        const found = ranges(view.current!.state.doc).find(({ node }) => node.attrs.key === beside.key);

        return found && (beside.side === 'before' ? found.from : found.to);
    };

    const insert = (kind: Choosable) => {
        const beside = palette?.beside;
        setPalette(null);
        const current = view.current!;
        if (kind === 'image') {
            if (beside) return onPicture?.(beside);
            const at = pictureSpot(current.state);
            if (at?.tr) apply(at.tr);

            return onPicture?.(at?.spot ?? null);
        }
        apply(insertBlock(current.state, emptyBlock(kind), beside && besides(beside)));
        current.focus();
    };

    const typed = state && focused ? mentionAt(state) : null;
    const mention = typed && typed.from !== dismissed ? typed : null;

    const mentionPerson = (person: Suggestion) => {
        const current = view.current!;
        const at = mentionAt(current.state);
        if (!at) return;
        const named = schema.text(person.name, [schema.mark('mention', { user: person.id, label: person.name })]);
        const tr = current.state.tr.replaceWith(at.from, at.to, [named, schema.text(' ')]);
        current.dispatch(tr.setSelection(TextSelection.create(tr.doc, at.from + person.name.length + 1)));
        current.focus();
    };
    const highlight = (option: string | null) => {
        const writing = view.current?.dom;
        if (option) writing?.setAttribute('aria-activedescendant', option);
        else writing?.removeAttribute('aria-activedescendant');
    };

    const place = state ? placeOf(state.selection.$from) : null;
    const range = state ? chosen(state) : null;
    const inside = !palette?.beside && place?.container.type.name === 'column' ? 'column' : 'root';
    const offer = offered(inside, frequent, rules).filter((kind) => kind.id !== 'image' || onPicture);
    const empty = !state || (state.doc.childCount === 1 && state.doc.firstChild!.content.size === 0 && !range);

    const clear = () => {
        const current = view.current!;
        // Pictures are not words: they stay.
        const pictures = picturesOf(toBlocks(current.state.doc)).map(toNode);
        const content = pictures.length > 0 ? pictures : [schema.node('paragraph')];
        const tr = current.state.tr.replaceWith(0, current.state.doc.content.size, content);
        current.dispatch(tr.setSelection(TextSelection.atStart(tr.doc)));
        current.focus();
    };

    const keep = (event: React.MouseEvent) => event.preventDefault();

    /** What can be done with the chosen blocks. */
    const actions = (first: number, last: number) => {
        const current = view.current!;
        const blocks = toBlocks(current.state.doc).slice(first, last + 1);
        const found = ranges(current.state.doc);
        const into = (where: 'above' | 'below') => {
            const node = found[where === 'above' ? first : last].node;
            current.dispatch(current.state.tr.setMeta(chosenKey, { anchor: null, head: null }));
            setPalette({
                slash: false,
                beside: { key: node.attrs.key as string, side: where === 'above' ? 'before' : 'after' },
            });
        };
        const columns = intoColumns(current.state, first, last);

        return (
            <div className="editor-chosen" role="group" aria-label={t('block.actions')}>
                <p className="muted">{t('block.chosen', { count: last - first + 1 })}</p>
                <Button type="button" variant="secondary" icon="move-up" onClick={() => step(first, true, false)}>
                    {t('block.move_up')}
                </Button>
                <Button type="button" variant="secondary" icon="move-down" onClick={() => step(first, false, false)}>
                    {t('block.move_down')}
                </Button>
                <Button type="button" variant="secondary" icon="create" onClick={() => into('above')}>
                    {t('block.insert_above')}
                </Button>
                <Button type="button" variant="secondary" icon="create" onClick={() => into('below')}>
                    {t('block.insert_below')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="duplicate"
                    onClick={() => {
                        apply(duplicateBlocks(current.state, first, last));
                        if (picturesOf(blocks).length > 0) announce('block.pictures_not_doubled');
                    }}
                >
                    {t('block.duplicate')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="copy"
                    onClick={() => {
                        const kept = { plain: plainText(blocks), blocks };
                        copied = kept;
                        const done = () => announce('block.copied', { count: blocks.length });
                        // Through a copy event the structure goes onto the clipboard itself, so
                        // that another tab can paste it.
                        let written = false;
                        const write = (event: ClipboardEvent) => {
                            if (!event.clipboardData) return;
                            event.preventDefault();
                            event.stopImmediatePropagation();
                            event.clipboardData.setData(BLOCKS_MIME, JSON.stringify(kept.blocks));
                            event.clipboardData.setData('text/plain', kept.plain);
                            written = true;
                        };
                        window.addEventListener('copy', write, true);
                        document.execCommand?.('copy');
                        window.removeEventListener('copy', write, true);
                        if (written) done();
                        else void navigator.clipboard.writeText(kept.plain).then(done);
                    }}
                >
                    {t('block.copy')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="card"
                    onClick={() => apply(convertRange(current.state, found[first].from, found[last].to, 'card'))}
                >
                    {t('block.to_cards')}
                </Button>
                {columns && (
                    <Button type="button" variant="secondary" icon="columns" onClick={() => apply(columns)}>
                        {t('block.to_columns')}
                    </Button>
                )}
                <Button
                    type="button"
                    variant="secondary"
                    icon="delete"
                    onClick={() => {
                        apply(removeBlocks(current.state, first, last));
                        current.focus();
                    }}
                >
                    {t('block.delete')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="check"
                    onClick={() => run((s, d) => (d?.(choose(s, { anchor: null, head: null })), true))}
                >
                    {t('block.done')}
                </Button>
            </div>
        );
    };

    return (
        <FieldShell id={`${id}-text`} label={t('posts.text')} error={error}>
            <div ref={surface} className="editor">
                <span ref={grip} hidden>
                    <AppIcon name="drag" />
                </span>
                {state && (
                    <div className="editor-bar" role="toolbar" aria-label={t('block.toolbar')}>
                        <IconButton
                            icon="create"
                            label={t('block.add')}
                            align="start"
                            onMouseDown={keep}
                            onClick={() => setPalette({ slash: false })}
                        />
                        <div className="editor-style">
                            <Select
                                label={t('block.style')}
                                icon="paragraph"
                                value={(place && targetOf(place.node)) || 'paragraph'}
                                options={styles
                                    .filter(([target]) => inside === 'root' || target !== 'code')
                                    .map(([target, icon]) => ({
                                        value: target,
                                        label: t(`block.${target}` as Key),
                                        icon,
                                    }))}
                                onChange={(target) => run(turnInto(target as Target))}
                            />
                        </div>
                        {toggles.map(([mark, icon]) => (
                            <IconButton
                                key={mark}
                                icon={icon}
                                label={t(`block.mark_${mark}` as Key)}
                                aria-pressed={active(state, mark)}
                                onMouseDown={keep}
                                onClick={() => run(toggleMark(schema.marks[mark]))}
                            />
                        ))}
                        <IconButton
                            icon="clear-format"
                            label={t('block.clear_format')}
                            onMouseDown={keep}
                            onClick={() => run(clearMarks)}
                        />
                        <IconButton
                            icon="align-center"
                            label={t('block.center')}
                            aria-pressed={place?.node.attrs.align === 'center'}
                            disabled={!place || !canCenter(place.node)}
                            onMouseDown={keep}
                            onClick={() => run(toggleCenter)}
                        />
                        <IconButton
                            icon="nbsp"
                            label={t('block.nbsp')}
                            onMouseDown={keep}
                            onClick={() => run(insertSpace)}
                        />
                        <IconButton
                            icon="drag"
                            label={t('block.choose_current')}
                            aria-pressed={range !== null}
                            onMouseDown={keep}
                            onClick={() => {
                                const current = view.current!;
                                const at = current.state.selection.$from.index(0);
                                if (range) current.dispatch(choose(current.state, { anchor: null, head: null }));
                                else pick(Math.min(at, current.state.doc.childCount - 1), false);
                            }}
                        />
                        <IconButton icon="undo" label={t('block.undo')} align="end" onClick={() => run(undo)} />
                    </div>
                )}
                {state && range && actions(range.first, range.last)}
                {state && !range && <BlockOptions state={state} dispatch={(tr) => apply(tr)} />}
                <div className="control control-area">
                    <AppIcon name="edit" className="control-icon" />
                    <div ref={host} className="editor-host">
                        {!state && <Skeleton shape="post" />}
                    </div>
                    {!empty && <ClearButton label={t('posts.text')} onClick={clear} />}
                </div>
                {mention && (
                    <MentionSuggest
                        id={`${id}-mentions`}
                        query={mention.query}
                        keys={suggestKeys}
                        onPick={mentionPerson}
                        onClose={() => setDismissed(mention.from)}
                        onHighlight={highlight}
                    />
                )}
                <MentionNotes blocks={value} />
                <p role="status" className="sr-only">
                    {said}
                </p>
                {loss && (
                    <div className="editor-loss" role="status">
                        <p className="label-icon">
                            <AppIcon name="about" />
                            {t('block.paste_lost')}
                        </p>
                        <Button type="button" variant="secondary" icon="compare" onClick={() => setCompare(true)}>
                            {t('block.paste_show')}
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="undo"
                            onClick={() => {
                                run(undo);
                                setLoss(null);
                            }}
                        >
                            {t('block.paste_undo')}
                        </Button>
                        <IconButton icon="clear" label={t('dialog.close')} align="end" onClick={() => setLoss(null)} />
                    </div>
                )}
            </div>
            {palette && <BlockPalette offer={offer} frequent={frequent} onPick={insert} onClose={closePalette} />}
            {loss && (
                <Dialog open={compare} title={t('block.paste_title')} icon="compare" onClose={() => setCompare(false)}>
                    <ul className="chips" aria-label={t('block.paste_removed')}>
                        {loss.lost.map((name) => (
                            <li key={name} className="status status-quiet">
                                {t(`block.lost_${name}` as Key)}
                            </li>
                        ))}
                    </ul>
                    <div className="side-by-side">
                        <div className="version-side">
                            <h3 className="font-semibold">{t('block.paste_before')}</h3>
                            <p className="post-text">{loss.before}</p>
                        </div>
                        <div className="version-side">
                            <h3 className="font-semibold">{t('block.paste_after')}</h3>
                            <PostBody blocks={loss.after} level={3} />
                        </div>
                    </div>
                </Dialog>
            )}
        </FieldShell>
    );
}
