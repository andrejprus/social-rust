/** The same rules the server applies to the words of a post. */

const blankLines = /(\n(?:[^\S\n\u00a0]*\n)+)/;
const edges = /^(?:[^\S\n\u00a0]*\n)+|(?:\n[^\S\n\u00a0]*)+$/g;

const unix = (text: string) => text.replace(/\r\n?/g, '\n');

/** Text that arrives in one piece: a blank line begins a new paragraph. */
export function paragraphs(text: string): string[] {
    return unix(text)
        .split(blankLines)
        .filter((_, index) => index % 2 === 0)
        .map((part) => part.replace(edges, ''))
        .filter((part) => part.trim() !== '');
}

let segmenter: Intl.Segmenter | undefined;

/** The characters a reader sees: a letter with its accents or an emoji is one. */
export function visibleLength(text: string): number {
    segmenter ??= new Intl.Segmenter();

    return [...segmenter.segment(text)].length;
}
