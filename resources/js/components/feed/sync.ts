/**
 * Keeps an open feed up to date without moving it: new posts are counted until asked for,
 * withdrawn ones are taken off in place and a corrected one waits for a click. One visible
 * tab asks for all of them, a hidden tab asks nothing.
 */
import { useRemember } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';

import type { PersonSummary } from '../../types';
import { sendJson } from '../../lib/send';
import type { PostBlock, PostView } from '../posts/types';
import type { FeedFilters, FeedItem, FeedTab, FeedWindow, Reading } from './types';

export const CHECK_MS = 30_000;
const SLOWEST_MS = 300_000;
const MAX_SHOWN = 500;
const CHANNEL = 'feed-sync';

interface Patch {
    id: string;
    post: PostView;
}

export interface Delta {
    seq: number;
    refresh: boolean;
    fresh: { count: number; authors: PersonSummary[] };
    items: FeedItem[] | null;
    since: string | null;
    gone: string[];
    revised: Patch[];
    counters: Patch[];
    tabs: FeedTab[];
}

interface State {
    seq: number;
    since: string;
    fresh: Delta['fresh'];
    /** The posts slipped in above since the slice was taken. */
    revealed: FeedItem[];
    /** Cards taken off, with the height each had. */
    gone: Record<string, number>;
    /** Posts as they are shown now, where that is not as they were loaded. */
    patched: Record<string, PostView>;
    /** Corrected posts whose new words wait for the reader. */
    waiting: Record<string, PostView>;
    /** Changes were lost: only reading the feed again is right. */
    stale: boolean;
}

/** The words a reader may be in the middle of; the counts of a poll are not among them. */
const words = (post: PostView) =>
    JSON.stringify([post.blocks, post.linkCard, post.editNote, post.topics], (key, value: unknown) =>
        key === 'state' ? undefined : value,
    );

const flat = (blocks: PostBlock[]): PostBlock[] =>
    blocks.flatMap((block) =>
        block.type === 'columns' ? block.columns.flatMap((column) => flat(column.blocks)) : [block],
    );

/** The blocks as the reader holds them, with the polls counted as they are now. */
function recounted(held: PostBlock[], fresh: PostBlock[]): PostBlock[] {
    const states = new Map(
        flat(fresh).flatMap((block) => (block.type === 'poll' ? [[block.key, block.state] as const] : [])),
    );
    const place = (blocks: PostBlock[]): PostBlock[] =>
        blocks.map((block) => {
            if (block.type === 'poll')
                return states.has(block.key) ? { ...block, state: states.get(block.key) } : block;
            if (block.type !== 'columns') return block;

            return { ...block, columns: block.columns.map((column) => ({ blocks: place(column.blocks) })) };
        });

    return place(held);
}

/** `state` after `delta`; `shown` is how a post looks before it, `height` how tall its card is. */
export function applied(
    state: State,
    delta: Delta,
    shown: (id: string) => PostView | undefined,
    height: (id: string) => number,
): State {
    // An answer that was overtaken changes nothing. One that asks for a reload always counts:
    // its number is lower when the page is ahead of the log.
    if (!delta.refresh && delta.seq < state.seq) return state;
    const gone = { ...state.gone };
    const patched = { ...state.patched };
    const waiting = { ...state.waiting };
    for (const id of delta.gone) {
        gone[id] ??= height(id);
        delete patched[id];
        delete waiting[id];
    }
    for (const { id, post } of [...delta.counters, ...delta.revised]) {
        const now = patched[id] ?? shown(id);
        if (!now || words(now) === words(post)) {
            patched[id] = post;
            delete waiting[id];
            continue;
        }
        // Who signs it, that it was edited and the counts show at once; the words stay until
        // asked for.
        const { author, coauthors, editedAt, historyPublic, comments, reactions } = post;
        patched[id] = {
            ...now,
            author,
            coauthors,
            editedAt,
            historyPublic,
            comments,
            reactions,
            blocks: recounted(now.blocks, post.blocks),
        };
        waiting[id] = post;
    }

    return {
        ...state,
        seq: delta.seq,
        since: delta.since ?? state.since,
        fresh: delta.items ? { count: 0, authors: [] } : delta.fresh,
        revealed: delta.items
            ? [...delta.items.filter((item) => !state.revealed.some((one) => one.id === item.id)), ...state.revealed]
            : state.revealed,
        gone,
        patched,
        waiting,
        stale: state.stale || delta.refresh,
    };
}

export function useFeedSync({
    tab,
    filters,
    window: slice,
    items,
    root,
    onTabs,
}: {
    tab: Reading;
    filters: FeedFilters;
    window: FeedWindow;
    items: FeedItem[];
    root: RefObject<HTMLElement | null>;
    onTabs?: (tabs: FeedTab[]) => void;
}) {
    const [state, setState] = useRemember<State>(
        {
            seq: slice.seq,
            since: slice.slice,
            fresh: { count: 0, authors: [] },
            revealed: [],
            gone: {},
            patched: {},
            waiting: {},
            stale: false,
        },
        `feed:${slice.key}`,
    );
    const [failed, setFailed] = useState(false);
    // The timer and the channel outlive renders, so they read what is current from here.
    const held = useRef({ state, items, filters, tab, onTabs });
    held.current = { state, items, filters, tab, onTabs };
    const running = useRef<Promise<Delta | null> | null>(null);

    const check = useCallback(
        (reveal = false): Promise<Delta | null> => {
            if (running.current) return reveal ? running.current.then(() => check(true)) : running.current;
            const { state: now, filters: wanted, tab: open } = held.current;
            const cards = [...(root.current?.querySelectorAll<HTMLElement>('[data-post]') ?? [])];
            // Those folded away or passed over are still on the page and are checked too.
            const folded = [...(root.current?.querySelectorAll<HTMLElement>('[data-holds]') ?? [])];
            const shown = [
                ...cards.map((card) => card.dataset.post!),
                ...folded.flatMap((holder) => holder.dataset.holds!.split(' ')),
            ].slice(0, MAX_SHOWN);
            const body = { ...wanted, tab: open, after: now.seq, since: now.since, shown, reveal };
            running.current = sendJson<Delta>('POST', '/feed/updates', body)
                .then(({ status, data }) => {
                    if (status !== 200 || !data) throw new Error(String(status));
                    const card = (id: string) => cards.find((one) => one.dataset.post === id);
                    // A card about to go takes the focus with it: the next one gets it.
                    const lost = data.gone.find((id) => card(id)?.contains(document.activeElement));
                    setState((previous) =>
                        applied(
                            previous,
                            data,
                            (id) => [...previous.revealed, ...held.current.items].find((item) => item.id === id)?.post,
                            (id) => card(id)?.offsetHeight ?? 0,
                        ),
                    );
                    if (lost) {
                        const at = cards.indexOf(card(lost)!);
                        (cards[at + 1] ?? cards[at - 1])?.focus({ preventScroll: true });
                    }
                    setFailed(false);
                    held.current.onTabs?.(data.tabs);

                    return data;
                })
                .catch(() => {
                    setFailed(true);
                    return null;
                })
                .finally(() => {
                    running.current = null;
                });

            return running.current;
        },
        [root, setState],
    );

    useEffect(() => {
        let timer: number | undefined;
        let wait = CHECK_MS;
        let leads = false;
        let release: (() => void) | undefined;
        let asking: AbortController | undefined;
        const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(CHANNEL);

        const tick = () => {
            window.clearTimeout(timer);
            timer = window.setTimeout(async () => {
                const before = held.current.state.seq;
                const delta = await check();
                // A missed check is made up by the next one; after a failure it comes later.
                wait = delta ? CHECK_MS : Math.min(wait * 2, SLOWEST_MS);
                if (delta && delta.seq > before) channel?.postMessage(delta.seq);
                if (leads && !document.hidden) tick();
            }, wait);
        };
        const lead = () => {
            leads = true;
            tick();
        };
        const stop = () => {
            leads = false;
            window.clearTimeout(timer);
            asking?.abort();
            release?.();
            release = undefined;
        };
        const start = () => {
            stop();
            if (document.hidden) return;
            void check();
            if (!navigator.locks) return lead();
            asking = new AbortController();
            navigator.locks
                .request(CHANNEL, { signal: asking.signal }, () => {
                    lead();

                    return new Promise<void>((resolve) => {
                        release = resolve;
                    });
                })
                .catch(() => {});
        };

        if (channel) {
            channel.onmessage = (event: MessageEvent<number>) => {
                if (!document.hidden && event.data > held.current.state.seq) void check();
            };
        }
        document.addEventListener('visibilitychange', start);
        start();

        return () => {
            document.removeEventListener('visibilitychange', start);
            stop();
            channel?.close();
        };
    }, [check]);

    /** Puts the corrected words of one card on the screen. */
    const update = (id: string) =>
        setState((previous) => {
            const { [id]: post, ...waiting } = previous.waiting;

            return post ? { ...previous, waiting, patched: { ...previous.patched, [id]: post } } : previous;
        });

    return { ...state, failed, check, update };
}
