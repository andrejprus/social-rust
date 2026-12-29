/** The same rules the server applies to the words of a post, for the counter and the blocks. */

const blankLines = /(\n(?:[^\S\n\u00a0]*\n)+)/;
const edges = /^(?:[^\S\n\u00a0]*\n)+|(?:\n[^\S\n\u00a0]*)+$/g;

const unix = (text: string) => text.replace(/\r\n?/g, '\n');

/** Several paragraphs typed or pasted at once become one block each. */
export function paragraphs(text: string): string[] {
    return unix(text)
        .split(blankLines)
        .filter((_, index) => index % 2 === 0)
        .map((part) => part.replace(edges, ''))
        .filter((part) => part.trim() !== '');
}

let segmenter: Intl.Segmenter | undefined;

const graphemes = (text: string) => {
    segmenter ??= new Intl.Segmenter();

    return segmenter.segment(text);
};

/** The characters a reader sees: a letter with its accents or an emoji is one. */
export const visibleLength = (text: string) => [...graphemes(text)].length;

export const postLength = (text: string) => paragraphs(text).reduce((sum, part) => sum + visibleLength(part), 0);

/** Where in `text` the first character over the limit starts, or null within it. */
export function overflowAt(text: string, max: number): number | null {
    let count = 0;
    let offset = 0;
    for (const [index, part] of text.split(blankLines).entries()) {
        if (index % 2 === 0 && part.trim() !== '') {
            for (const { index: at } of graphemes(part)) {
                if (++count > max) return offset + at;
            }
        }
        offset += part.length;
    }

    return null;
}

export interface Paragraph {
    key: string;
    text: string;
}

const freshKey = () => `p${Math.random().toString(36).slice(2, 10)}`;

/**
 * Gives each paragraph the key it had before, so that a block can be told apart from the others
 * across saves, tabs and branches. Unchanged paragraphs are matched first, in order; an edited
 * one keeps the key of the paragraph that stood in its place; a new one gets a key of its own.
 */
export function alignParagraphs(parts: string[], before: Paragraph[], fresh: () => string = freshKey): Paragraph[] {
    // The longest run of paragraphs that are unchanged and in the same order.
    const length = Array.from({ length: parts.length + 1 }, () =>
        Array.from<number>({ length: before.length + 1 }).fill(0),
    );
    for (let i = parts.length - 1; i >= 0; i -= 1) {
        for (let j = before.length - 1; j >= 0; j -= 1) {
            length[i][j] =
                parts[i] === before[j].text ? length[i + 1][j + 1] + 1 : Math.max(length[i + 1][j], length[i][j + 1]);
        }
    }
    const kept: [number, number][] = [];
    for (let i = 0, j = 0; i < parts.length && j < before.length;) {
        if (parts[i] === before[j].text) kept.push([i++, j++]);
        else if (length[i + 1][j] >= length[i][j + 1]) i += 1;
        else j += 1;
    }

    const keys = Array.from<string | undefined>({ length: parts.length });
    let [fromPart, fromBefore] = [0, 0];
    for (const [i, j] of [...kept, [parts.length, before.length] as [number, number]]) {
        // Between two unchanged ones, edited paragraphs keep their keys by position.
        for (let at = 0; fromPart + at < i && fromBefore + at < j; at += 1) {
            keys[fromPart + at] = before[fromBefore + at].key;
        }
        if (i < parts.length) keys[i] = before[j].key;
        [fromPart, fromBefore] = [i + 1, j + 1];
    }

    return parts.map((text, index) => ({ key: keys[index] ?? fresh(), text }));
}
