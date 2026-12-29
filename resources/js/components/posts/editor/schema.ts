/**
 * What the editor can hold: exactly the blocks and marks the server keeps. Anything else is
 * dropped while it is parsed, styles and classes included.
 */

import { Schema, type DOMOutputSpec, type MarkSpec, type NodeSpec } from 'prosemirror-model';

import { codeLanguages } from '../blocks';

const key = { key: { default: '' } };

/** Only addresses of the web and of mail ever become links. */
export const safeHref = (href: string | null) =>
    href && /^(https?:\/\/|mailto:)[^\s]+$/i.test(href) && href.length <= 2000 ? href : null;

const ratioClass = { even: 'post-columns-even', first_wide: 'post-columns-first', last_wide: 'post-columns-last' };

/**
 * An address of a picture this application serves. A copy brings its pictures along as
 * attributes, and nothing from outside may make the page ask another host for one.
 */
export const ownPicture = (url: string | null) =>
    url && /^\/posts\/[A-Za-z0-9]+\/media\/\d+(\?share=[A-Za-z0-9_-]+)?$/.test(url) ? url : null;

/** What a copied poll carries: the words, and pictures of its answers by their file. */
function readPoll(json: string | null) {
    try {
        const poll = JSON.parse(json ?? '') as { question?: unknown; options?: unknown };
        if (typeof poll.question !== 'string' || !Array.isArray(poll.options)) return false;
        const options = (poll.options as Record<string, unknown>[]).map((option) => ({
            ...option,
            url: ownPicture(typeof option.url === 'string' ? option.url : null) ?? undefined,
        }));

        return { poll: { ...poll, options } };
    } catch {
        return false;
    }
}

const nodes: Record<string, NodeSpec> = {
    doc: { content: 'block+' },
    paragraph: {
        group: 'block cell',
        content: 'inline*',
        whitespace: 'pre',
        attrs: { ...key, align: { default: null } },
        parseDOM: [
            { tag: 'p', getAttrs: (dom) => ({ align: dom.getAttribute('data-align') === 'center' ? 'center' : null }) },
        ],
        toDOM: (node) =>
            node.attrs.align === 'center'
                ? ['p', { class: 'post-text text-center', 'data-align': 'center' }, 0]
                : ['p', { class: 'post-text' }, 0],
    },
    heading: {
        group: 'block cell',
        content: 'inline*',
        whitespace: 'pre',
        defining: true,
        attrs: { ...key, level: { default: 2 } },
        parseDOM: [
            { tag: 'h1', attrs: { level: 2 } },
            { tag: 'h2', attrs: { level: 2 } },
            { tag: 'h3', attrs: { level: 3 } },
            { tag: 'h4', attrs: { level: 3 } },
            { tag: 'h5', attrs: { level: 3 } },
            { tag: 'h6', attrs: { level: 3 } },
        ],
        toDOM: (node) =>
            node.attrs.level === 2 ? ['h2', { class: 'post-heading' }, 0] : ['h3', { class: 'post-subheading' }, 0],
    },
    quote: {
        group: 'block cell',
        content: 'inline*',
        whitespace: 'pre',
        defining: true,
        attrs: { ...key, source: { default: '' } },
        parseDOM: [{ tag: 'blockquote', getAttrs: (dom) => ({ source: dom.getAttribute('data-source') ?? '' }) }],
        toDOM: (node) => ['blockquote', { class: 'post-quote post-text', 'data-source': node.attrs.source }, 0],
    },
    list: {
        group: 'block cell',
        content: 'item+',
        attrs: { ...key, style: { default: 'bullet' }, start: { default: 1 }, continues: { default: false } },
        parseDOM: [
            {
                tag: 'ul',
                getAttrs: (dom) => ({
                    style:
                        dom.getAttribute('data-style') === 'check' || dom.querySelector('input[type=checkbox]')
                            ? 'check'
                            : 'bullet',
                }),
            },
            {
                tag: 'ol',
                getAttrs: (dom) => ({
                    style: 'ordered',
                    start: Number(dom.getAttribute('start')) || 1,
                    continues: dom.getAttribute('data-continues') === 'true',
                }),
            },
        ],
        toDOM: (node): DOMOutputSpec => {
            const style = node.attrs.style as string;
            const attrs = {
                class: `post-list post-list-${style}`,
                'data-style': style,
                'data-continues': String(node.attrs.continues),
            };

            return style === 'ordered' ? ['ol', { ...attrs, start: String(node.attrs.start) }, 0] : ['ul', attrs, 0];
        },
    },
    item: {
        content: 'inline*',
        whitespace: 'pre',
        defining: true,
        attrs: { depth: { default: 0 }, checked: { default: false } },
        parseDOM: [
            {
                tag: 'li',
                getAttrs: (dom) => ({
                    depth: Math.min(Number(dom.getAttribute('data-depth')) || 0, 3),
                    checked:
                        dom.getAttribute('data-checked') === 'true' ||
                        dom.querySelector('input[type=checkbox]')?.hasAttribute('checked') === true,
                }),
            },
        ],
        toDOM: (node) => [
            'li',
            {
                class: `editor-item depth-${node.attrs.depth}`,
                'data-depth': String(node.attrs.depth),
                'data-checked': String(node.attrs.checked),
            },
            0,
        ],
    },
    // Not `code`: that is the mark, and ProseMirror refuses one name for both.
    codeBlock: {
        group: 'block',
        content: 'text*',
        marks: '',
        code: true,
        defining: true,
        attrs: { ...key, language: { default: 'plaintext' }, lineNumbers: { default: false } },
        parseDOM: [
            {
                tag: 'pre',
                preserveWhitespace: 'full',
                getAttrs: (dom) => {
                    const language = dom.getAttribute('data-language') ?? '';

                    return {
                        language: codeLanguages.includes(language) ? language : 'plaintext',
                        lineNumbers: dom.getAttribute('data-lines') === 'true',
                    };
                },
            },
        ],
        // Nothing corrects or completes what is typed here.
        toDOM: (node) => [
            'pre',
            {
                class: 'code editor-code',
                'data-language': node.attrs.language as string,
                'data-lines': String(node.attrs.lineNumbers),
                spellcheck: 'false',
                autocorrect: 'off',
                autocapitalize: 'off',
                translate: 'no',
            },
            ['code', 0],
        ],
    },
    divider: {
        group: 'block',
        atom: true,
        selectable: true,
        attrs: key,
        parseDOM: [{ tag: 'hr' }],
        toDOM: () => ['hr', { class: 'post-divider' }],
    },
    card: {
        group: 'block cell',
        content: 'inline*',
        whitespace: 'pre',
        defining: true,
        attrs: key,
        parseDOM: [{ tag: 'div[data-card]' }],
        toDOM: () => ['div', { class: 'post-card post-text', 'data-card': '' }, 0],
    },
    columns: {
        group: 'block',
        content: 'column{2,3}',
        isolating: true,
        attrs: { ...key, ratio: { default: 'even' }, mobileOrder: { default: [] } },
        parseDOM: [
            {
                tag: 'div[data-columns]',
                getAttrs: (dom) => {
                    const ratio = dom.getAttribute('data-columns') ?? '';
                    const order = (dom.getAttribute('data-order') ?? '').split(',').filter(Boolean).map(Number);
                    // Kept only when it places every column exactly once.
                    const whole =
                        order.length >= 2 && [...order].sort((a, b) => a - b).every((place, index) => place === index);

                    return { ratio: ratio in ratioClass ? ratio : 'even', mobileOrder: whole ? order : [] };
                },
            },
        ],
        toDOM: (node) => [
            'div',
            {
                class: `post-columns ${ratioClass[node.attrs.ratio as keyof typeof ratioClass]} post-columns-${node.childCount}`,
                'data-columns': node.attrs.ratio as string,
                'data-order': (node.attrs.mobileOrder as number[]).join(','),
            },
            0,
        ],
    },
    column: {
        content: 'cell+',
        isolating: true,
        parseDOM: [{ tag: 'div[data-column]' }],
        toDOM: () => ['div', { class: 'post-column editor-column', 'data-column': '' }, 0],
    },
    image: {
        group: 'block cell',
        atom: true,
        selectable: true,
        attrs: {
            ...key,
            media: { default: 0 },
            alt: { default: '' },
            caption: { default: '' },
            url: { default: '' },
            width: { default: 0 },
            height: { default: 0 },
            fullWidth: { default: false },
        },
        // Pictures come from uploads alone: only a copy of one, naming its stored file, is read
        // back. The server checks that the file is the author's.
        parseDOM: [
            {
                tag: 'figure[data-media]',
                getAttrs: (dom) => {
                    const media = Number(dom.getAttribute('data-media'));
                    const url = ownPicture(dom.getAttribute('data-url'));
                    if (!Number.isInteger(media) || media <= 0 || !url) return false;

                    return {
                        media,
                        url,
                        alt: dom.getAttribute('data-alt') ?? '',
                        caption: dom.getAttribute('data-caption') ?? '',
                        width: Number(dom.getAttribute('data-width')) || 0,
                        height: Number(dom.getAttribute('data-height')) || 0,
                        fullWidth: dom.getAttribute('data-full') === 'true',
                    };
                },
            },
        ],
        toDOM: (node) => [
            'figure',
            {
                class: node.attrs.fullWidth ? 'post-cover' : '',
                'data-media': String(node.attrs.media),
                'data-url': node.attrs.url as string,
                'data-alt': node.attrs.alt as string,
                'data-caption': node.attrs.caption as string,
                'data-width': String(node.attrs.width),
                'data-height': String(node.attrs.height),
                'data-full': String(node.attrs.fullWidth),
            },
            [
                'img',
                {
                    src: node.attrs.url,
                    alt: node.attrs.alt,
                    width: String(node.attrs.width),
                    height: String(node.attrs.height),
                    class: 'post-picture',
                },
            ],
            ['figcaption', { class: 'muted' }, node.attrs.caption as string],
        ],
    },
    // Edited in its own card under the text; here it shows what it asks.
    poll: {
        group: 'block',
        atom: true,
        selectable: true,
        attrs: { ...key, poll: { default: null } },
        parseDOM: [{ tag: 'div[data-poll]', getAttrs: (dom) => readPoll(dom.getAttribute('data-poll')) }],
        toDOM: (node) => {
            const poll = node.attrs.poll as { question?: string; options?: { label: string }[] } | null;

            return [
                'div',
                { class: 'post-poll editor-poll', 'data-poll': JSON.stringify(node.attrs.poll) },
                ['p', { class: 'font-semibold' }, poll?.question || '?'],
                ['ul', ...(poll?.options ?? []).map((option): DOMOutputSpec => ['li', option.label || '-'])],
            ];
        },
    },
    text: { group: 'inline' },
};

const marks: Record<string, MarkSpec> = {
    // A person's name. Typing at its end is not part of it.
    mention: {
        attrs: { user: {}, label: {} },
        inclusive: false,
        excludes: 'mention link code',
        parseDOM: [
            {
                tag: 'span[data-mention]',
                getAttrs: (dom) => {
                    const user = Number(dom.getAttribute('data-mention'));

                    return Number.isInteger(user) && user > 0
                        ? { user, label: dom.getAttribute('data-label') ?? '' }
                        : false;
                },
            },
        ],
        toDOM: (mark) => [
            'span',
            { class: 'mention', 'data-mention': String(mark.attrs.user), 'data-label': mark.attrs.label as string },
            0,
        ],
    },
    link: {
        attrs: { href: {} },
        inclusive: false,
        parseDOM: [
            {
                tag: 'a[href]',
                getAttrs: (dom) => {
                    const href = safeHref(dom.getAttribute('href'));

                    return href ? { href } : false;
                },
            },
        ],
        toDOM: (mark) => ['a', { href: mark.attrs.href as string, class: 'link', rel: 'noopener noreferrer' }, 0],
    },
    bold: {
        parseDOM: [
            { tag: 'strong' },
            // Some editors wrap a whole document in a bold tag that is not bold.
            { tag: 'b', getAttrs: (dom) => dom.style.fontWeight !== 'normal' && null },
        ],
        toDOM: () => ['strong', 0],
    },
    italic: { parseDOM: [{ tag: 'em' }, { tag: 'i' }], toDOM: () => ['em', 0] },
    strike: { parseDOM: [{ tag: 's' }, { tag: 'del' }, { tag: 'strike' }], toDOM: () => ['s', 0] },
    highlight: { parseDOM: [{ tag: 'mark' }], toDOM: () => ['mark', 0] },
    code: { parseDOM: [{ tag: 'code' }], toDOM: () => ['code', { class: 'inline-code', spellcheck: 'false' }, 0] },
};

export const schema = new Schema({ nodes, marks });
