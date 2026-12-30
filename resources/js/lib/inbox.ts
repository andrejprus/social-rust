/**
 * What the tabs of one browser tell each other about the notification list: only that it
 * changed. Each then asks the server for itself, so nothing about an event passes between them.
 */
import { useEffect, useRef } from 'react';

const NAME = 'notifications';

export function announceInbox() {
    if (typeof BroadcastChannel === 'undefined') return;
    const channel = new BroadcastChannel(NAME);
    channel.postMessage('changed');
    channel.close();
}

/** Runs `changed` when another tab says so, and when this one is looked at again. */
export function useInboxSignal(changed: () => void) {
    const current = useRef(changed);
    current.current = changed;
    useEffect(() => {
        const run = () => current.current();
        const shown = () => {
            if (document.visibilityState === 'visible') run();
        };
        const channel = typeof BroadcastChannel === 'undefined' ? null : new BroadcastChannel(NAME);
        if (channel) channel.onmessage = run;
        document.addEventListener('visibilitychange', shown);

        return () => {
            channel?.close();
            document.removeEventListener('visibilitychange', shown);
        };
    }, []);
}
