/** The mentions of a post, read from its text. */

import { walk } from './blocks';
import type { Mark, PostBlock } from './types';

export interface Mentioned {
    /** The name as the text writes it. */
    name: string;
    mark: Mark;
}

/** Each person once, in the order the text first names them. */
export function mentionsOf(blocks: PostBlock[]): Mentioned[] {
    const texts = walk(blocks).flatMap((block): { text: string; marks?: Mark[] }[] => {
        switch (block.type) {
            case 'paragraph':
            case 'heading':
            case 'quote':
            case 'card':
                return [block];
            case 'list':
                return block.items;
            default:
                return [];
        }
    });
    const found = new Map<string, Mentioned>();
    for (const { text, marks = [] } of texts) {
        for (const mark of marks) {
            if (mark.type !== 'mention') continue;
            const name = text.slice(mark.from, mark.to);
            const id = String(mark.user ?? mark.seen?.key ?? mark.seen?.href ?? name);
            if (!found.has(id)) found.set(id, { name, mark });
        }
    }

    return [...found.values()];
}
