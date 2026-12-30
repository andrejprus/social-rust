/**
 * The browser's side of push: what it can do, its own subscription, and the messages between
 * the page and the service worker.
 */
import { useEffect, useRef } from 'react';

export const WORKER = '/sw.js';

export function pushSupported() {
    return 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
}

export function browserName(agent: string): 'chrome' | 'edge' | 'firefox' | 'safari' | 'other' {
    if (/Edg(e|A|iOS)?\//.test(agent)) return 'edge';
    if (/Firefox\/|FxiOS/.test(agent)) return 'firefox';
    if (/Chrome\/|CriOS/.test(agent)) return 'chrome';
    return /Safari\//.test(agent) ? 'safari' : 'other';
}

export function deviceClass(agent: string, touchPoints: number): 'desktop' | 'mobile' {
    // A tablet of Apple names itself a computer, which no computer with touch does.
    const tablet = /Macintosh/.test(agent) && touchPoints > 1;
    return tablet || /Mobi|Android|iPhone|iPad/.test(agent) ? 'mobile' : 'desktop';
}

/** The public key as the browser takes it. */
export function keyBytes(key: string): Uint8Array<ArrayBuffer> {
    const plain = atob(
        key
            .replaceAll('-', '+')
            .replaceAll('_', '/')
            .padEnd(Math.ceil(key.length / 4) * 4, '='),
    );
    return Uint8Array.from(plain, (char) => char.charCodeAt(0));
}

/** The hash of an address, as the server names a registration. */
export async function markOf(endpoint: string): Promise<string> {
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(endpoint));
    return [...new Uint8Array(digest)].map((byte) => byte.toString(16).padStart(2, '0')).join('');
}

export async function currentSubscription(): Promise<PushSubscription | null> {
    const registration = await navigator.serviceWorker.getRegistration(WORKER);
    return (await registration?.pushManager.getSubscription()) ?? null;
}

/**
 * Registers the worker and subscribes, keeping a subscription the browser already holds unless
 * `renew` says that its address no longer works.
 */
export async function subscribeBrowser(publicKey: string, renew = false): Promise<PushSubscription> {
    await navigator.serviceWorker.register(WORKER);
    const registration = await navigator.serviceWorker.ready;
    let held = await registration.pushManager.getSubscription();
    if (held && renew) {
        await held.unsubscribe();
        held = null;
    }
    return (
        held ?? registration.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: keyBytes(publicKey) })
    );
}

/** Closes the alerts still shown for what has been read. */
export function closeShown(ids: number[] | 'all') {
    if (typeof navigator === 'undefined' || !('serviceWorker' in navigator)) return;
    if (ids !== 'all' && ids.length === 0) return;
    void navigator.serviceWorker
        .getRegistration(WORKER)
        .then((registration) =>
            registration?.active?.postMessage(ids === 'all' ? { type: 'close', all: true } : { type: 'close', ids }),
        )
        .catch(() => {});
}

/** Runs `arrived` when the worker says that a push came. */
export function usePushSignal(arrived: () => void) {
    const current = useRef(arrived);
    current.current = arrived;
    useEffect(() => {
        if (!('serviceWorker' in navigator)) return;
        const heard = (event: MessageEvent<{ type?: string }>) => {
            if (event.data?.type === 'push') current.current();
        };
        navigator.serviceWorker.addEventListener('message', heard);
        navigator.serviceWorker.startMessages();

        return () => navigator.serviceWorker.removeEventListener('message', heard);
    }, []);
}
