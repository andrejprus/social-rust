/**
 * The life of the session as the browser sees it: what the tabs tell each other, and how long is
 * left before it ends. Nothing about the account but its number passes between tabs.
 */
import type { Method } from '@inertiajs/core';

export interface Deadlines {
    /** Seconds an unused session lasts; none while the browser stays signed in. */
    idle: number | null;
    /** Seconds until it ends however busy it is. */
    ends: number;
}

export const CHANNEL = 'session';

/** Said on the window when the server answered a request that is not a visit. */
export const USED = 'session:used';

export type Message = { type: 'signed-out'; account: number } | { type: 'alive'; account: number };

export const openChannel = () => (typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(CHANNEL));

/**
 * Makes the other tabs leave when this one logs out. A session that only ran out is not passed
 * on: a tab keeps what was typed until it asks the server itself.
 */
export function createTabSync(leave: () => void, stop: () => void, channel = openChannel()) {
    let account = 0;
    let method: Method = 'get';
    if (channel) {
        channel.onmessage = ({ data }: MessageEvent<Message>) => {
            if (data.type !== 'signed-out' || data.account !== account || account === 0) return;
            account = 0;
            stop();
            leave();
        };
    }

    return {
        sent: (next: Method) => {
            method = next;
        },
        shown: (next: number, endedElsewhere: boolean) => {
            if (account !== 0 && next === 0) {
                // Requests for the account that left have nothing to say any more.
                stop();
                if (method !== 'get' || endedElsewhere) channel?.postMessage({ type: 'signed-out', account });
            }
            account = next;
        },
    };
}

/** How long before the end the warning shows: five minutes, or half of a shorter session. */
export const warnBefore = (lifetime: number) => Math.min(300, lifetime / 2);

export type Phase = 'ok' | 'soon' | 'over';

/** Where a session stands at `now`, and which of its two limits comes first. All in milliseconds. */
export function phaseOf(now: number, idleAt: number | null, endsAt: number, idle: number | null) {
    const absolute = idleAt === null || endsAt <= idleAt;
    const left = (absolute ? endsAt : idleAt) - now;
    const warn = warnBefore(absolute ? 600 : (idle ?? 600)) * 1000;
    const phase: Phase = left <= 0 ? 'over' : left <= warn ? 'soon' : 'ok';

    return { phase, absolute, minutes: Math.max(1, Math.ceil(left / 60_000)) };
}
