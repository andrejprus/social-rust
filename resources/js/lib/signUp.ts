import { useEffect, useRef, useState } from 'react';

/** How long before a slow answer is spoken of, and how long before it is given up on. */
const SLOW_AFTER = 5_000;
const GIVE_UP_AFTER = 60_000;

export type SignUpPhase = 'idle' | 'submitting' | 'awaiting_result' | 'invalid' | 'retryable' | 'complete';

function newKey(): string {
    return globalThis.crypto?.randomUUID?.() ?? `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
}

/**
 * One sending at a time. The flag is set before anything is awaited, so two events of one tick
 * cannot send twice. The same fields keep their key, so a repeat after a lost answer is known to
 * the server; changed fields are a new attempt.
 */
export function useSignUp(cancel: () => void) {
    const [phase, setPhase] = useState<SignUpPhase>('idle');
    const inFlight = useRef(false);
    const attempt = useRef<{ key: string; fields: string } | null>(null);
    const timers = useRef<number[]>([]);
    const settle = (next: SignUpPhase) => {
        timers.current.forEach((timer) => window.clearTimeout(timer));
        timers.current = [];
        inFlight.current = next === 'complete';
        setPhase(next);
    };
    useEffect(() => () => timers.current.forEach((timer) => window.clearTimeout(timer)), []);

    return {
        phase,
        busy: phase === 'submitting' || phase === 'awaiting_result' || phase === 'complete',
        /** The key to send `fields` under, or null while a sending is still out. */
        begin(fields: object): string | null {
            if (inFlight.current) return null;
            inFlight.current = true;
            const said = JSON.stringify(fields);
            if (attempt.current?.fields !== said) attempt.current = { key: newKey(), fields: said };
            setPhase('submitting');
            timers.current = [
                window.setTimeout(() => setPhase('awaiting_result'), SLOW_AFTER),
                // Stops the waiting here only: the server may still finish what it was asked.
                window.setTimeout(() => {
                    cancel();
                    settle('retryable');
                }, GIVE_UP_AFTER),
            ];

            return attempt.current.key;
        },
        succeeded: () => settle('complete'),
        refused: () => settle('invalid'),
        lost: () => settle('retryable'),
        /** Whatever else ended the visit. */
        finished() {
            if (inFlight.current) setPhase((now) => (now === 'complete' ? now : 'idle'));
            if (timers.current.length) {
                timers.current.forEach((timer) => window.clearTimeout(timer));
                timers.current = [];
                inFlight.current = false;
            }
        },
    };
}
