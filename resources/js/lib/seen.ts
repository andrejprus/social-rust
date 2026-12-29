import { useEffect, useRef } from 'react';

import { sendJson } from './send';

const WAIT_MS = 1500;
const MOST = 100;

/**
 * Tells the server which cards of `list` were on the screen, and which one is at the top, so
 * that they stop counting as new and the feed can be opened where it was left. A report
 * that fails is sent again with the next one.
 */
export function useSeen(count: number) {
    const list = useRef<HTMLDivElement>(null);
    const waiting = useRef(new Set<string>());
    const told = useRef(new Set<string>());
    const visible = useRef(new Set<Element>());
    const timer = useRef<number | undefined>(undefined);

    useEffect(() => {
        const root = list.current;
        if (!root || typeof IntersectionObserver === 'undefined') return;

        const send = () => {
            window.clearTimeout(timer.current);
            timer.current = undefined;
            const posts = [...waiting.current].slice(0, MOST);
            const top = [...visible.current].sort(
                (a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top,
            )[0] as HTMLElement | undefined;
            const position = top?.dataset.post;
            if (posts.length === 0) return;
            for (const id of posts) waiting.current.delete(id);
            sendJson('PUT', '/feed/reads', { posts, position }, true)
                .then(({ status }) => {
                    if (status !== 200) throw new Error(String(status));
                })
                .catch(() => {
                    for (const id of posts) {
                        waiting.current.add(id);
                        told.current.delete(id);
                    }
                });
        };
        const observer = new IntersectionObserver(
            (entries) => {
                for (const entry of entries) {
                    const id = (entry.target as HTMLElement).dataset.post!;
                    if (!entry.isIntersecting) {
                        visible.current.delete(entry.target);
                        continue;
                    }
                    visible.current.add(entry.target);
                    if (!told.current.has(id)) {
                        told.current.add(id);
                        waiting.current.add(id);
                    }
                }
                timer.current ??= window.setTimeout(send, WAIT_MS);
            },
            // Half of a card, or half of the screen for a card taller than it.
            { threshold: [0, 0.5], rootMargin: '0px 0px -25% 0px' },
        );
        for (const card of root.querySelectorAll<HTMLElement>('[data-post]')) observer.observe(card);

        return () => {
            observer.disconnect();
            visible.current.clear();
            if (timer.current !== undefined) send();
        };
    }, [count]);

    return list;
}
