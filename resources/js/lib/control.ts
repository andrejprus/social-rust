import { usePage } from '@inertiajs/react';
import { useEffect, type RefObject } from 'react';

/** Empties a text control the way typing would, so `onChange` and dependents see it, then focuses it. */
export function clearControl(control: HTMLInputElement | HTMLTextAreaElement | null) {
    if (!control) return;

    const prototype = control instanceof HTMLTextAreaElement ? HTMLTextAreaElement : HTMLInputElement;
    Object.getOwnPropertyDescriptor(prototype.prototype, 'value')!.set!.call(control, '');
    control.dispatchEvent(new Event('input', { bubbles: true }));
    control.focus();
}

/** Closes a popup on a press or a focus move outside of it. */
export function useDismiss(container: RefObject<HTMLElement | null>, open: boolean, close: () => void) {
    useEffect(() => {
        if (!open) return;

        const outside = (event: Event) => {
            const target = event.target;
            if (target instanceof Node && !container.current?.contains(target)) close();
        };

        document.addEventListener('pointerdown', outside);
        document.addEventListener('focusin', outside);

        return () => {
            document.removeEventListener('pointerdown', outside);
            document.removeEventListener('focusin', outside);
        };
    }, [container, open, close]);
}

/** Closes a popup when the address changes: the header stays, so it would stay open. */
export function useCloseOnVisit(close: () => void) {
    const { url } = usePage();

    useEffect(() => close(), [url, close]);
}
