/**
 * Selects the quoted words where they stand under `root` and brings them into view. Spaces
 * and line ends are passed over, so words split by marks or lines are still found.
 */
export function showWords(root: Element, words: string): boolean {
    const wanted = words.replace(/\s+/g, '');
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const places: [Node, number][] = [];
    let text = '';
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        const value = node.nodeValue ?? '';
        for (let at = 0; at < value.length; at += 1) {
            if (/\s/.test(value.charAt(at))) continue;

            text += value.charAt(at);
            places.push([node, at]);
        }
    }
    const from = wanted === '' ? -1 : text.indexOf(wanted);
    const start = places[from];
    const end = places[from + wanted.length - 1];
    if (from < 0 || !start || !end) return false;

    const range = document.createRange();
    range.setStart(start[0], start[1]);
    range.setEnd(end[0], end[1] + 1);
    const selection = window.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
    start[0].parentElement?.scrollIntoView({ block: 'center' });

    return true;
}
