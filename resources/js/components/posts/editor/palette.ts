/** The kinds of block on offer, where each may go and in what order they are listed. */

import type { IconName } from '../../AppIcon';
import { freshKey } from '../blocks';
import { emptyPoll } from '../poll';
import type { BlockKind, PostBlock } from '../types';
import type { Insertable } from './commands';

export type Choosable = Insertable | 'image';

export interface Kind {
    id: Choosable;
    type: BlockKind;
    icon: IconName;
}

export const kinds: Kind[] = [
    { id: 'paragraph', type: 'paragraph', icon: 'paragraph' },
    { id: 'heading2', type: 'heading', icon: 'heading' },
    { id: 'heading3', type: 'heading', icon: 'heading' },
    { id: 'quote', type: 'quote', icon: 'quote' },
    { id: 'bullet', type: 'list', icon: 'list' },
    { id: 'ordered', type: 'list', icon: 'list-numbers' },
    { id: 'check', type: 'list', icon: 'list-check' },
    { id: 'code', type: 'code', icon: 'code-block' },
    { id: 'divider', type: 'divider', icon: 'divider' },
    { id: 'card', type: 'card', icon: 'card' },
    { id: 'columns', type: 'columns', icon: 'columns' },
    { id: 'image', type: 'image', icon: 'photo' },
    { id: 'poll', type: 'poll', icon: 'polls' },
];

export interface BlockRules {
    root: string[];
    column: string[];
}

/** The server names the same in `content`; a test keeps them alike. */
export const defaultRules: BlockRules = {
    root: ['paragraph', 'heading', 'quote', 'list', 'code', 'divider', 'card', 'columns', 'image', 'poll'],
    column: ['paragraph', 'heading', 'quote', 'list', 'card', 'image'],
};

/** Only what may go where the caret is; what the author often uses comes first. */
export function offered(inside: 'root' | 'column', frequent: string[], rules: BlockRules = defaultRules): Kind[] {
    const rank = (kind: Kind) => {
        const at = frequent.indexOf(kind.type);

        return at < 0 ? frequent.length : at;
    };

    return kinds
        .filter((kind) => rules[inside].includes(kind.type))
        .map((kind, order) => ({ kind, order }))
        .sort((a, b) => rank(a.kind) - rank(b.kind) || a.order - b.order)
        .map(({ kind }) => kind);
}

/** What a block of this kind looks like, to see before putting it in. */
export function sample(kind: Choosable, words: (key: string) => string): PostBlock | null {
    const key = freshKey();
    const item = (text: string, checked = false) => ({ text, depth: 0, checked });
    const card = (text: string) => ({ type: 'card' as const, key: freshKey(), text });
    const lines = [words('first'), words('second')];
    switch (kind) {
        case 'paragraph':
            return { type: 'paragraph', key, text: words('paragraph') };
        case 'heading2':
            return { type: 'heading', key, level: 2, text: words('heading') };
        case 'heading3':
            return { type: 'heading', key, level: 3, text: words('heading') };
        case 'quote':
            return { type: 'quote', key, text: words('quote'), source: words('source') };
        case 'bullet':
        case 'ordered':
        case 'check':
            return {
                type: 'list',
                key,
                style: kind,
                start: 1,
                continues: false,
                items: lines.map((line, index) => item(line, kind === 'check' && index === 0)),
            };
        case 'code':
            return {
                type: 'code',
                key,
                language: 'javascript',
                line_numbers: true,
                text: 'const answer = 42;\nconsole.log(answer);',
            };
        case 'divider':
            return { type: 'divider', key };
        case 'card':
            return card(words('card'));
        case 'columns':
            return {
                type: 'columns',
                key,
                ratio: 'even',
                mobile_order: [0, 1],
                columns: lines.map((line) => ({ blocks: [card(line)] })),
            };
        case 'image':
            return null;
        case 'poll':
            return {
                type: 'poll',
                key,
                ...emptyPoll(),
                question: words('question'),
                options: lines.map((line) => ({ key: freshKey(), label: line })),
            };
    }
}
