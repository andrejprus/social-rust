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
