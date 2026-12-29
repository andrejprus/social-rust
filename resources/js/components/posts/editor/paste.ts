/**
 * What comes from the clipboard: outside styles and anything the server would not keep are
 * taken away before it is read, tabs become indentation, and what was lost is named.
 */

import { Fragment, Slice, type Node } from 'prosemirror-model';

import { safeHref, schema } from './schema';

export type Lost =
    | 'colours'
    | 'fonts'
    | 'alignment'
    | 'underline'
    | 'raised'
    | 'tables'
    | 'pictures'
    | 'embedded'
    | 'links';

const INDENT = '    ';

export const tabsToIndent = (text: string) => text.replace(/\t/g, INDENT);

const styled: [Lost, RegExp][] = [
    ['colours', /(^|;)\s*(color|background(-color)?)\s*:(?!\s*(transparent|inherit|initial))/i],
    ['fonts', /(^|;)\s*font(-family|-size)?\s*:/i],
    ['alignment', /text-align\s*:\s*(right|center|justify)/i],
    ['underline', /text-decoration[^;]*underline/i],
];

const removed: [Lost | null, string][] = [
    [null, 'script, style, meta, link, title, noscript, template'],
    ['pictures', 'img, picture, svg, canvas'],
    ['embedded', 'iframe, video, audio, object, embed, button, select, textarea, input:not([type=checkbox])'],
];

/** Lines of nested lists stand side by side, each saying how deep it was. */
function flatten(list: Element) {
    const lines: Element[] = [];
    const walk = (of: Element, depth: number) => {
        for (const child of Array.from(of.children)) {
            if (child.matches('ul, ol')) {
                walk(child, depth + 1);
                continue;
            }
            const inner = Array.from(child.querySelectorAll(':scope > ul, :scope > ol'));
            for (const nested of inner) nested.remove();
            child.setAttribute('data-depth', String(Math.min(depth, 3)));
            lines.push(child);
            for (const nested of inner) walk(nested, depth + 1);
        }
    };
    walk(list, 0);
    list.replaceChildren(...lines);
}

const inlineElements = 'a, b, i, em, strong, s, del, strike, mark, code, span, font, u, ins, sup, sub';

/**
 * Line breaks in the source of a page are only spaces, and those between blocks are nothing.
 * The editor keeps every one it is given, so they are settled here. Code stays as it is.
 */
function spaced(body: HTMLElement) {
    const walker = body.ownerDocument.createTreeWalker(body, NodeFilter.SHOW_TEXT);
    const found: Text[] = [];
    for (let node = walker.nextNode(); node; node = walker.nextNode()) found.push(node as Text);
    for (const node of found) {
        const parent = node.parentElement!;
        if (parent.closest('pre') || !/[\r\n]/.test(node.data)) {
            node.data = tabsToIndent(node.data);
            continue;
        }
        const between = !node.previousElementSibling?.matches(inlineElements);
        if (between && /^[ \t\r\n]*$/.test(node.data)) {
            node.remove();
            continue;
        }
        let text = node.data.replace(/[ \t]*[\r\n][ \t\r\n]*/g, ' ');
        if (!parent.matches(inlineElements)) {
            if (!node.previousSibling) text = text.replace(/^ /, '');
            if (!node.nextSibling) text = text.replace(/ $/, '');
        }
        node.data = tabsToIndent(text);
    }
}

export function cleanHtml(html: string): { html: string; lost: Lost[] } {
    const page = new DOMParser().parseFromString(html, 'text/html');
    const body = page.body;
    const lost = new Set<Lost>();
    for (const [name, selector] of removed) {
        for (const element of Array.from(page.querySelectorAll(selector))) {
            if (name && body.contains(element)) lost.add(name);
            element.remove();
        }
    }
    if (body.querySelector('u, ins')) lost.add('underline');
    if (body.querySelector('sup, sub')) lost.add('raised');
    if (body.querySelector('font')) lost.add('fonts');
    for (const element of Array.from(body.querySelectorAll('[style]'))) {
        const style = element.getAttribute('style') ?? '';
        for (const [name, pattern] of styled) if (pattern.test(style)) lost.add(name);
        // A bold tag that says it is not bold is only a wrapper.
        if (element.matches('b') && /font-weight\s*:\s*normal/i.test(style)) element.replaceWith(...element.childNodes);
    }
    for (const link of Array.from(body.querySelectorAll('a[href]'))) {
        if (!safeHref(link.getAttribute('href'))) lost.add('links');
    }
    for (const table of Array.from(body.querySelectorAll('table'))) {
        lost.add('tables');
        const rows = Array.from(table.querySelectorAll('tr')).map((row) => {
            const line = page.createElement('p');
            line.textContent = Array.from(row.querySelectorAll('th, td'))
                .map((cell) => cell.textContent?.trim() ?? '')
                .join(INDENT);

            return line;
        });
        table.replaceWith(...rows);
    }
    for (const list of Array.from(body.querySelectorAll('ul, ol'))) {
        if (!list.closest('li')) flatten(list);
    }
    for (const element of Array.from(body.querySelectorAll('*'))) {
        for (const attribute of ['style', 'class', 'id']) element.removeAttribute(attribute);
    }
    // A copy made in this editor holds its line breaks on purpose.
    if (!html.includes('data-pm-slice')) spaced(body);

    return { html: body.innerHTML, lost: [...lost] };
}

const listLine = /^( *)(?:([-*•])|(\d{1,4})[.)]) +(.*)$/;

/** Plain text: a line is a paragraph; lines that start like a list become one. */
export function fromPlainText(value: string): Slice {
    const found: Node[] = [];
    let items: Node[] = [];
    let style = '';
    let start = 1;
    const flush = () => {
        if (items.length > 0) found.push(schema.node('list', { style, start }, items));
        items = [];
    };
    const all = tabsToIndent(value.replace(/\r\n?/g, '\n')).split('\n');
    for (const line of all) {
        const listed = listLine.exec(line);
        if (!listed) {
            flush();
            // A single line is put into the text as it is, spaces and all.
            if (line.trim() !== '' || (all.length === 1 && line !== '')) {
                found.push(schema.node('paragraph', null, schema.text(line)));
            }
            continue;
        }
        const [, spaces, , number, text] = listed;
        const next = number ? 'ordered' : 'bullet';
        if (next !== style) flush();
        if (items.length === 0) [style, start] = [next, number ? Number(number) : 1];
        const depth = Math.min(Math.floor(spaces.length / INDENT.length), 3);
        items.push(schema.node('item', { depth }, text ? schema.text(text) : []));
    }
    flush();
    const open = (node: Node | undefined) => (node?.type.name === 'paragraph' ? 1 : 0);

    return new Slice(Fragment.from(found), open(found[0]), open(found[found.length - 1]));
}
