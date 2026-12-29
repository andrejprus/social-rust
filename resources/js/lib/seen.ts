import { useEffect, useRef } from 'react';

import { sendJson } from './send';

const WAIT_MS = 1500;
/** A card half on the screen for this long was read, not only passed. */
export const READ_MS = 3000;
const MOST = 100;

export interface Reading {
    tab: string;
    /** The list is a plain chronology: a stretch read through is noted as one. */
    ranged: boolean;
    zone: string;
    /** Nothing is noted of what the reader sees. */
    silent: boolean;
}

/** At least half of the card is on the screen, or it fills half of the screen. */
export const halfSeen = (entry: IntersectionObserverEntry) =>
    entry.isIntersecting &&
    (entry.intersectionRatio >= 0.5 ||
        (entry.rootBounds !== null && entry.intersectionRect.height >= entry.rootBounds.height / 2));

/** The first and last card of the stretch read without a gap that holds a card just read. */
export function stretch(cards: string[], read: Set<string>, fresh: Set<string>): [string, string] | undefined {
    let from = 0;
    for (let at = 0; at <= cards.length; at += 1) {
        if (at < cards.length && read.has(cards[at])) continue;
        const run = cards.slice(from, at);
        from = at + 1;
        if (run.length > 1 && run.some((id) => fresh.has(id))) return [run[0], run[run.length - 1]];
    }

    return undefined;
}

/**
 * Tells the server which cards of the list were on the screen, which stayed long enough to
 * count as read and which one is at the top, so that the feed can be opened where it was
 * left. A report that fails is sent again with the next one.
 */
export function useSeen(cards: string, reading: Reading) {
    const list = useRef<HTMLDivElement>(null);
    const waiting = useRef({ seen: new Set<string>(), read: new Set<string>() });
    const told = useRef(new Set<string>());
    const read = useRef(new Set<string>());
    const visible = useRef(new Set<Element>());
    const dwell = useRef(new Map<string, number>());
    const timer = useRef<number | undefined>(undefined);
    // The card at the top, and the one the server was last told of.
    const top = useRef<string | undefined>(undefined);
    const placed = useRef<string | undefined>(undefined);
    const { tab, ranged, zone, silent } = reading;

    useEffect(() => {
        const root = list.current;
        if (!root || silent || typeof IntersectionObserver === 'undefined') return;

        const send = () => {
            window.clearTimeout(timer.current);
            timer.current = undefined;
            const posts = [...waiting.current.seen].slice(0, MOST);
            const readNow = [...waiting.current.read].slice(0, MOST);
            const position = top.current;
            if (posts.length === 0 && readNow.length === 0 && position === placed.current) return;
            placed.current = position;
            for (const id of posts) waiting.current.seen.delete(id);
            for (const id of readNow) waiting.current.read.delete(id);
            // What is folded away or passed over breaks a stretch: nobody read through it.
            // Copies stacked on a card belong to it and break nothing.
            const order = [...root.querySelectorAll<HTMLElement>('[data-post], [data-holds]')]
                .filter((card) => card.dataset.post || !card.closest('[data-post]'))
                .map((card) => card.dataset.post ?? '');
            const range = ranged ? stretch(order, read.current, new Set(readNow)) : undefined;
            const body = { posts, read: readNow, position, range, tab, zone };
            sendJson('PUT', '/feed/reads', body, true)
                .then(({ status }) => {
                    if (status !== 200) throw new Error(String(status));
                })
                .catch(() => {
                    for (const id of posts) {
                        waiting.current.seen.add(id);
                        told.current.delete(id);
                    }
                    for (const id of readNow) waiting.current.read.add(id);
                    placed.current = undefined;
                });
        };
        const later = () => {
            timer.current ??= window.setTimeout(send, WAIT_MS);
        };
        const leave = (id: string) => {
            window.clearTimeout(dwell.current.get(id));
            dwell.current.delete(id);
        };
        const stay = (id: string) => {
            if (read.current.has(id) || dwell.current.has(id)) return;
            dwell.current.set(
                id,
                window.setTimeout(() => {
                    // A tab nobody looks at reads nothing.
                    if (document.hidden) return leave(id);
                    read.current.add(id);
                    waiting.current.read.add(id);
                    later();
                }, READ_MS),
            );
        };
        // A card that stayed on the screen while the tab was away is timed again.
        const back = () => {
            if (document.hidden) return;
            for (const card of visible.current) stay((card as HTMLElement).dataset.post!);
        };
        const observer = new IntersectionObserver(
            (entries) => {
                for (const entry of entries) {
                    const id = (entry.target as HTMLElement).dataset.post!;
                    if (!halfSeen(entry)) {
                        visible.current.delete(entry.target);
                        leave(id);
                        continue;
                    }
                    visible.current.add(entry.target);
                    if (!told.current.has(id)) {
                        told.current.add(id);
                        waiting.current.seen.add(id);
                    }
                    stay(id);
                }
                // Measured while the cards are on the page: the last report may go out after.
                const first = [...visible.current].sort(
                    (a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top,
                )[0] as HTMLElement | undefined;
                top.current = first?.dataset.post ?? top.current;
                later();
            },
            // Steps fine enough to notice when a card taller than the screen fills half of it.
            { threshold: Array.from({ length: 21 }, (_, step) => step / 20), rootMargin: '0px 0px -25% 0px' },
        );
        for (const card of root.querySelectorAll<HTMLElement>('[data-post]')) observer.observe(card);
        document.addEventListener('visibilitychange', back);
        const held = dwell.current;

        return () => {
            observer.disconnect();
            document.removeEventListener('visibilitychange', back);
            for (const id of held.keys()) window.clearTimeout(held.get(id));
            held.clear();
            // The last report still needs what was on the screen.
            if (timer.current !== undefined) send();
            visible.current.clear();
        };
    }, [cards, tab, ranged, zone, silent]);

    return list;
}
