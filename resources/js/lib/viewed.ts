import { useEffect, useRef } from 'react';

import { report, type Source, type ViewKind } from './insights';
import { halfSeen } from './seen';

/** Less than this on the screen is passing by, not viewing. */
export const VIEW_MS = 1000;

/** Posts already counted since the site was loaded: meeting one again is a repeat. */
const counted = new Set<string>();

/**
 * Counts a view once at least half of the element was on a visible tab for a moment. It
 * counts again only after the element had left the screen altogether. What is rendered but
 * never shown, a page fetched ahead for instance, counts nothing.
 */
export function useViewed<E extends HTMLElement>(
    post: string,
    source: Source | (() => Source),
    kind: ViewKind = 'view',
) {
    const ref = useRef<E>(null);
    const from = useRef(source);
    useEffect(() => {
        from.current = source;
    });

    useEffect(() => {
        const element = ref.current;
        if (!element || typeof IntersectionObserver === 'undefined') return;
        let timer: number | undefined;
        let shown = false;
        let done = false;

        const stop = () => {
            window.clearTimeout(timer);
            timer = undefined;
        };
        const start = () => {
            if (done || !shown || document.hidden || timer !== undefined) return;
            timer = window.setTimeout(() => {
                timer = undefined;
                done = true;
                const where = from.current;
                report({
                    post,
                    kind,
                    source: typeof where === 'function' ? where() : where,
                    again: counted.has(post),
                });
                counted.add(post);
            }, VIEW_MS);
        };
        const observer = new IntersectionObserver(
            ([entry]) => {
                shown = halfSeen(entry);
                if (!entry.isIntersecting) done = false;
                if (shown) start();
                else stop();
            },
            { threshold: Array.from({ length: 21 }, (_, step) => step / 20) },
        );
        const visibility = () => (document.hidden ? stop() : start());
        observer.observe(element);
        document.addEventListener('visibilitychange', visibility);

        return () => {
            stop();
            observer.disconnect();
            document.removeEventListener('visibilitychange', visibility);
        };
    }, [post, kind]);

    return ref;
}
