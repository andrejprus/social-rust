import type { Key } from './i18n';

export interface Toast {
    id: number;
    message: Key;
    kind: 'success' | 'error';
    retry?: () => void;
    /** What the button of `retry` says, where trying again is not it. */
    action?: { label: Key; icon: 'login' | 'refresh' };
}

let toasts: Toast[] = [];
let nextId = 0;
const listeners = new Set<() => void>();

function set(next: Toast[]) {
    toasts = next;
    for (const listener of listeners) listener();
}

export const dismissToast = (id: number) => set(toasts.filter((toast) => toast.id !== id));

/** Shows a short message over the page. The same message is not stacked twice. */
export function toast(message: Key, kind: Toast['kind'] = 'success', retry?: () => void, action?: Toast['action']) {
    const id = ++nextId;
    set([...toasts.filter((old) => old.message !== message), { id, message, kind, retry, action }]);

    // Errors stay until they are read.
    if (kind === 'success') setTimeout(() => dismissToast(id), 6000);
}

export const toastStore = {
    subscribe: (listener: () => void) => {
        listeners.add(listener);
        return () => void listeners.delete(listener);
    },
    read: () => toasts,
    server: (): Toast[] => empty,
};

const empty: Toast[] = [];
