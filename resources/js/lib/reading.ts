import { useEffect, type RefObject } from 'react';

import { entrySource, eventId, report, shareToken, type Source } from './insights';
import { sendJson } from './send';

/** After this long without touching anything, nobody is taken to be reading. */
export const IDLE_MS = 60_000;
const TICK_MS = 1000;
const SEND_EVERY = 10_000;
const ACTIVITY = ['scroll', 'pointermove', 'pointerdown', 'keydown', 'touchstart', 'wheel'] as const;

/**
 * Measures how far the text of a post inside `root` is read: the furthest block, the active
 * time on a visible tab, chapters gone back to and links pressed.
 */
export function useReading(root: RefObject<HTMLElement | null>, post: string, mode: 'page' | 'reader') {
    useEffect(() => {
        const body = root.current?.querySelector<HTMLElement>('[data-post-text] .post-body');
        if (!body || typeof IntersectionObserver === 'undefined') return;
        const blocks = [...body.children];
        if (blocks.length === 0) return;
        const headings = blocks.flatMap((block, at) => (/^H[1-6]$/.test(block.tagName) ? [at] : []));
        const session = eventId();
        const source: Source = mode === 'reader' ? 'reader' : entrySource();
        const token = shareToken();

        const onScreen = new Set<number>();
        const seen = new Set<number>();
        const returns = new Map<number, number>();
        let deepest = 0;
        let active = 0;
        let section = -1;
        let firstHeading: number | null = null;
        let finished = false;
        let jumped = false;
        let touched = Date.now();
        let sent = '';

        const progress = () => ({
            session,
            post,
            source,
            mode,
            token,
            active_ms: active,
            blocks: blocks.length,
            deepest,
            middle: deepest * 2 >= blocks.length,
            finished,
            jumped,
            first_heading_ms: firstHeading,
            returns: [...returns].map(([chapter, count]) => ({ chapter, count })),
        });
        const send = () => {
            // Nothing is told of a text that was never looked at.
            if (deepest === 0 || active === 0) return;
            const body = progress();
            const mark = JSON.stringify(body);
            if (mark === sent) return;
            sent = mark;
            sendJson('POST', '/insights/reading', body, true)
                .then(({ status }) => {
                    if (status !== 200) sent = '';
                })
                // The next report holds everything this one did.
                .catch(() => (sent = ''));
        };
        const look = () => {
            if (onScreen.size === 0) return;
            const top = Math.min(...onScreen);
            const now = headings.filter((at) => at <= top).length - 1;
            // Back to an earlier chapter is a return to it.
            if (now >= 0 && section > now) returns.set(now, (returns.get(now) ?? 0) + 1);
            section = now;
        };
        const observer = new IntersectionObserver(
            (entries) => {
                for (const entry of entries) {
                    const at = blocks.indexOf(entry.target);
                    const enough =
                        entry.isIntersecting &&
                        (entry.intersectionRatio >= 0.5 ||
                            (entry.rootBounds !== null &&
                                entry.intersectionRect.height >= entry.rootBounds.height / 2));
                    if (!enough) {
                        onScreen.delete(at);
                        continue;
                    }
                    onScreen.add(at);
                    if (document.hidden) continue;
                    seen.add(at);
                    deepest = Math.max(deepest, at + 1);
                    if (headings.length > 0 && at === headings[0]) firstHeading ??= active;
                }
                if (!finished && seen.has(blocks.length - 1)) {
                    finished = true;
                    // Got to the end with most of the text never on the screen.
                    jumped = jumped || seen.size * 2 < blocks.length;
                }
                look();
            },
            { threshold: [0, 0.25, 0.5, 0.75, 1] },
        );
        for (const block of blocks) observer.observe(block);

        const activity = (event: Event) => {
            touched = Date.now();
            if (event instanceof KeyboardEvent && event.key === 'End' && !finished) jumped = true;
        };
        const tick = window.setInterval(() => {
            if (!document.hidden && onScreen.size > 0 && Date.now() - touched < IDLE_MS) active += TICK_MS;
        }, TICK_MS);
        const sending = window.setInterval(send, SEND_EVERY);
        const visibility = () => {
            if (document.hidden) send();
            else touched = Date.now();
        };
        const press = (event: MouseEvent) => {
            const link = (event.target as HTMLElement).closest('a[href^="http"]');
            if (link) report({ post, kind: 'link', source, after_end: finished });
        };
        for (const name of ACTIVITY) document.addEventListener(name, activity, { capture: true, passive: true });
        document.addEventListener('visibilitychange', visibility);
        window.addEventListener('pagehide', send);
        body.addEventListener('click', press);

        return () => {
            send();
            window.clearInterval(tick);
            window.clearInterval(sending);
            observer.disconnect();
            for (const name of ACTIVITY) document.removeEventListener(name, activity, { capture: true });
            document.removeEventListener('visibilitychange', visibility);
            window.removeEventListener('pagehide', send);
            body.removeEventListener('click', press);
        };
    }, [root, post, mode]);
}
