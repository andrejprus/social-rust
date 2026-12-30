/**
 * The online status. A signed-in tab that is in view and in use says so once a minute, and the
 * marks on screen ask for theirs together. Nothing is asked for a mark that cannot be seen.
 */
import { useEffect, useSyncExternalStore } from 'react';

import { SIGNED_IN, signedOut } from './expired';
import { BACKGROUND, IDLE_MS } from './poll';
import { getJson, sendJson } from './send';

export type PresenceState = 'online' | 'busy' | 'away' | 'offline' | 'unknown';

export interface PresenceStatus {
    state: PresenceState;
    seen: 'hour' | 'today' | 'week' | null;
    reason: string | null;
}

const BEAT_MS = 60_000;
const READ_MS = 30_000;
/** The most one request asks about, as the server reads them. */
const BATCH = 30;
const HEADERS = { ...BACKGROUND, [SIGNED_IN]: '1' };
const SIGNS_OF_LIFE = ['pointerdown', 'pointermove', 'keydown', 'scroll', 'focus'] as const;

let lastInput = 0;
let lastBeat = 0;

const seenInput = () => {
    lastInput = Date.now();
};

function beat() {
    const now = Date.now();
    const idle = now - lastInput;
    // A tab left alone says nothing, so that the lease runs out and the session is not held open.
    if (document.visibilityState !== 'visible' || idle >= IDLE_MS || now - lastBeat < BEAT_MS - 1000) return;
    lastBeat = now;
    void sendJson('POST', `/presence/heartbeat?idle=${Math.round(idle / 1000)}`, {}, false, HEADERS).catch(() => {});
}

/** `member` is the account in use: what one account was told is nothing to the next. */
export function useHeartbeat(member: number | null) {
    useEffect(() => {
        if (member !== owner) {
            owner = member;
            publish(EMPTY);
        }
        if (member === null) return;
        // Arriving on a page is itself a sign of life.
        seenInput();
        beat();
        const timer = window.setInterval(beat, BEAT_MS);
        for (const sign of SIGNS_OF_LIFE) window.addEventListener(sign, woke, { passive: true });
        document.addEventListener('visibilitychange', shown);

        return () => {
            window.clearInterval(timer);
            for (const sign of SIGNS_OF_LIFE) window.removeEventListener(sign, woke);
            document.removeEventListener('visibilitychange', shown);
        };
    }, [member]);
}

interface Snapshot {
    statuses: ReadonlyMap<number, PresenceStatus & { at: number }>;
    /** The last read did not come through: what is shown may be out of date. */
    failed: boolean;
    /** When this was published, so that age is judged again as time passes. */
    now: number;
}

const EMPTY: Snapshot = { statuses: new Map(), failed: false, now: 0 };
let snapshot = EMPTY;
let owner: number | null = null;
const listeners = new Set<() => void>();
/** How many marks in view ask about each person. */
const watched = new Map<number, number>();
let timer: number | undefined;
let soon: number | undefined;
let reading = false;
let again = false;

function publish(next: Snapshot) {
    snapshot = next;
    for (const listener of listeners) listener();
}

/** Those in view that were never read, or not for a while. */
const due = () => [...watched.keys()].filter((id) => Date.now() - (snapshot.statuses.get(id)?.at ?? 0) >= READ_MS / 2);

async function read(ids: number[]) {
    if (ids.length === 0 || document.visibilityState !== 'visible') return;
    if (lastInput && Date.now() - lastInput >= IDLE_MS) return;
    if (reading) {
        again = true;
        return;
    }
    reading = true;
    const asker = owner;
    try {
        for (let at = 0; at < ids.length; at += BATCH) {
            const part = ids.slice(at, at + BATCH);
            const answer = await getJson<{ statuses: Record<string, PresenceStatus> }>(
                `/presence/status?ids=${part.join(',')}`,
                HEADERS,
            );
            if (answer.status === 401) {
                window.clearInterval(timer);
                timer = undefined;
                signedOut();
                return;
            }
            if (answer.status !== 200 || !answer.data) throw new Error('presence');
            if (asker !== owner) return;
            const now = Date.now();
            const statuses = new Map(snapshot.statuses);
            for (const [id, status] of Object.entries(answer.data.statuses))
                statuses.set(Number(id), { ...status, at: now });
            publish({ statuses, failed: false, now });
        }
    } catch {
        publish({ ...snapshot, failed: true, now: Date.now() });
    } finally {
        reading = false;
        if (again) {
            again = false;
            schedule();
        }
    }
}

const tick = () => {
    // Told even when nothing is read, so that an old status stops passing for a current one.
    publish({ ...snapshot, now: Date.now() });
    void read([...watched.keys()]);
};

/** Reads what is new or old at once and all of it every so often, while anything is in view. */
function schedule() {
    window.clearTimeout(soon);
    soon = window.setTimeout(() => void read(due()), 50);
    if (watched.size > 0 && timer === undefined) {
        timer = window.setInterval(tick, READ_MS);
    } else if (watched.size === 0 && timer !== undefined) {
        window.clearInterval(timer);
        timer = undefined;
    }
}

/** Input after a long pause reads at once, instead of waiting for the next round. */
function woke() {
    const idle = Date.now() - lastInput;
    seenInput();
    if (idle >= IDLE_MS) {
        beat();
        schedule();
    }
}

function shown() {
    if (document.visibilityState !== 'visible') return;
    beat();
    publish({ ...snapshot, now: Date.now() });
    schedule();
}

export function retryPresence() {
    publish({ ...snapshot, failed: false });
    seenInput();
    void read([...watched.keys()]);
}

function watch(id: number) {
    watched.set(id, (watched.get(id) ?? 0) + 1);
    schedule();

    return () => {
        const count = (watched.get(id) ?? 1) - 1;
        if (count > 0) watched.set(id, count);
        else watched.delete(id);
        schedule();
    };
}

const subscribe = (listener: () => void) => {
    listeners.add(listener);

    return () => listeners.delete(listener);
};

/** The status of `id`, asked for while `element` is in view. */
export function usePresence(id: number, element: React.RefObject<Element | null>) {
    const current = useSyncExternalStore(
        subscribe,
        () => snapshot,
        () => EMPTY,
    );
    useEffect(() => {
        const node = element.current;
        if (!node || typeof IntersectionObserver === 'undefined') return watch(id);
        let stop: (() => void) | undefined;
        const observer = new IntersectionObserver(([entry]) => {
            if (entry?.isIntersecting) stop ??= watch(id);
            else {
                stop?.();
                stop = undefined;
            }
        });
        observer.observe(node);

        return () => {
            observer.disconnect();
            stop?.();
        };
    }, [id, element]);

    const status = current.statuses.get(id);
    // What was not read again in two rounds may no longer be so.
    const old = status !== undefined && current.now - status.at > 2 * READ_MS;

    return { status, failed: current.failed || old };
}
