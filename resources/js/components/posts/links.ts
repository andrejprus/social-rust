/** Web addresses in the words of a post. */
import type { Mark, PostBlock } from './types';

/** Without the punctuation of the sentence around it; a bracket only as far as it closes one. */
function trimmed(url: string) {
    const opens: Record<string, string> = { ')': '(', ']': '[', '}': '{' };
    for (;;) {
        const last = url.slice(-1);
        if (/[.,;:!?'*_~»”’]/.test(last)) url = url.slice(0, -1);
        else if (opens[last] && url.split(last).length > url.split(opens[last]).length) url = url.slice(0, -1);
        else return url;
    }
}

export function extract(text: string): { url: string; from: number }[] {
    return [...text.matchAll(/https?:\/\/[^\s<>"]+/gi)].map((found) => ({
        url: trimmed(found[0]),
        from: found.index,
    }));
}

const TRACKING = /^(utm_[^=]*|fbclid|gclid)(=|$)/i;

/** The address without the tags that follow who clicked; unchanged if it has none. */
export function stripTracking(url: string) {
    const hashAt = url.indexOf('#');
    const hash = hashAt < 0 ? '' : url.slice(hashAt);
    const rest = hashAt < 0 ? url : url.slice(0, hashAt);
    const queryAt = rest.indexOf('?');
    if (queryAt < 0) return url;
    const pairs = rest.slice(queryAt + 1).split('&');
    const kept = pairs.filter((pair) => !TRACKING.test(pair));
    if (kept.length === pairs.length) return url;

    return rest.slice(0, queryAt) + (kept.length > 0 ? `?${kept.join('&')}` : '') + hash;
}

interface Text {
    text: string;
    marks?: Mark[];
}

/** Rewrites every address of one text and moves the marks with the words. */
function cleaned<T extends Text>(of: T): T {
    let { text } = of;
    let marks = of.marks ?? [];
    let changed = false;
    for (const { url, from } of extract(text).reverse()) {
        const short = stripTracking(url);
        if (short === url) continue;
        changed = true;
        const end = from + url.length;
        const move = (at: number) => (at >= end ? at - (url.length - short.length) : Math.min(at, from + short.length));
        text = text.slice(0, from) + short + text.slice(end);
        marks = marks.map((mark) => ({ ...mark, from: move(mark.from), to: move(mark.to) }));
    }
    marks = marks.map((mark) => {
        if (mark.type !== 'link' || !mark.href || stripTracking(mark.href) === mark.href) return mark;
        changed = true;
        return { ...mark, href: stripTracking(mark.href) };
    });

    return changed ? { ...of, text, marks: marks.filter((mark) => mark.to > mark.from) } : of;
}

/** The post with the tracking tags of its addresses removed; the same list if it had none. */
export function withoutTracking(blocks: PostBlock[]): PostBlock[] {
    let changed = false;
    const next = blocks.map((block): PostBlock => {
        let result = block;
        if (block.type === 'paragraph' || block.type === 'heading' || block.type === 'quote' || block.type === 'card') {
            result = cleaned(block);
        } else if (block.type === 'list') {
            const items = block.items.map((item) => cleaned(item));
            if (items.some((item, at) => item !== block.items[at])) result = { ...block, items };
        } else if (block.type === 'columns') {
            const columns = block.columns.map((column) => {
                const inner = withoutTracking(column.blocks);
                return inner === column.blocks ? column : { ...column, blocks: inner };
            });
            if (columns.some((column, at) => column !== block.columns[at])) {
                result = { ...block, columns } as PostBlock;
            }
        }
        changed ||= result !== block;

        return result;
    });

    return changed ? next : blocks;
}

/** Whether the post names a web address at all. */
export function hasAddress(blocks: PostBlock[]): boolean {
    return blocks.some((block) => {
        const texts: Text[] =
            block.type === 'list'
                ? block.items
                : block.type === 'paragraph' ||
                    block.type === 'heading' ||
                    block.type === 'quote' ||
                    block.type === 'card'
                  ? [block]
                  : [];
        if (block.type === 'columns') return block.columns.some((column) => hasAddress(column.blocks));

        return texts.some(
            ({ text, marks }) =>
                extract(text).length > 0 || (marks ?? []).some((mark) => /^https?:/i.test(mark.href ?? '')),
        );
    });
}

function host(url: string) {
    try {
        return new URL(url).hostname.replace(/^www\./, '');
    } catch {
        return null;
    }
}

/**
 * The host a link goes to when its words name another one, as `bank.example` over an address
 * elsewhere; `null` when the words are honest or name no address.
 */
export function misleading(text: string, href: string): string | null {
    const named = /^(?:https?:\/\/)?((?:[\p{L}\p{N}-]+\.)+\p{L}{2,})(?:[/?#:]|$)/iu.exec(text.trim());
    if (!named) return null;
    const goes = host(href);
    const says = host(`https://${named[1]}`);

    return goes !== null && goes !== says ? goes : null;
}
