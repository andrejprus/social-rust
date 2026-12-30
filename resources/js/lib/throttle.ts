/**
 * A submission refused for coming too often. It remembers which form was sent, so that the wait is
 * shown there and the page is not replaced.
 */
export interface Refusal {
    form: string;
    /** When another try is allowed, in milliseconds since the epoch. */
    until: number;
}

const DEFAULT_SECONDS = 60;

let sent: string | null = null;
let refusal: Refusal | null = null;
const listeners = new Set<() => void>();

function set(next: Refusal | null) {
    refusal = next;
    for (const listener of listeners) listener();
}

export const throttle = {
    sending: (form: string) => {
        sent = form;
        if (refusal) set(null);
    },
    /** Whether a form is there to show it. */
    refused: (seconds: number) => {
        if (sent === null) return false;
        const wait = Number.isFinite(seconds) && seconds > 0 ? seconds : DEFAULT_SECONDS;
        set({ form: sent, until: Date.now() + wait * 1000 });

        return true;
    },
    done: () => {
        sent = null;
    },
    subscribe: (listener: () => void) => {
        listeners.add(listener);

        return () => void listeners.delete(listener);
    },
    read: () => refusal,
    server: (): Refusal | null => null,
};
