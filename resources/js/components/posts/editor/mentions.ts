/** Where a mention is being typed, and what keeps a written one honest. */

import type { Mark, Node } from 'prosemirror-model';
import { Plugin, type EditorState, type Transaction } from 'prosemirror-state';

import { schema } from './schema';

export interface Typed {
    /** Where the "@" stands. */
    from: number;
    to: number;
    query: string;
}

/** The "@name" just before the caret, outside code and outside a mention already made. */
export function mentionAt(state: EditorState): Typed | null {
    const { empty, $from } = state.selection;
    if (!empty || !$from.parent.isTextblock || $from.parent.type.spec.code) return null;
    if (schema.marks.mention.isInSet($from.marks()) || schema.marks.code.isInSet($from.marks())) return null;
    const before = $from.parent.textBetween(0, $from.parentOffset, '\n', '\ufffc');
    const match = /(?:^|[\s(])@([^\s@]{0,30})$/u.exec(before);

    return match ? { from: $from.pos - match[1].length - 1, to: $from.pos, query: match[1] } : null;
}

/** The mentions of one block whose words are no longer the name they were made with. */
function broken(block: Node, start: number): { from: number; to: number; mark: Mark }[] {
    const found: { from: number; to: number; mark: Mark }[] = [];
    let run: { mark: Mark; from: number; text: string } | null = null;
    const close = () => {
        if (run && run.text !== run.mark.attrs.label) {
            found.push({ from: run.from, to: run.from + run.text.length, mark: run.mark });
        }
        run = null;
    };
    block.forEach((child, offset) => {
        const mark = schema.marks.mention.isInSet(child.marks);
        if (mark && run && mark.eq(run.mark)) {
            run.text += child.text ?? '';

            return;
        }
        close();
        if (mark) run = { mark, from: start + offset, text: child.text ?? '' };
    });
    close();

    return found;
}

/**
 * A mention is the whole name or nothing: erase or change a letter of it and the link goes,
 * while the words stay.
 */
export function wholeMentions(): Plugin {
    return new Plugin({
        appendTransaction(transactions, _before, state) {
            if (!transactions.some((tr) => tr.docChanged)) return null;
            let tr: Transaction | null = null;
            state.doc.descendants((node, pos) => {
                if (!node.isTextblock) return true;
                for (const { from, to, mark } of broken(node, pos + 1)) {
                    tr ??= state.tr;
                    tr.removeMark(from, to, mark);
                }

                return false;
            });

            return tr;
        },
    });
}
