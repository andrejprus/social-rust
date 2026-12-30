import { useEffect } from 'react';

/**
 * Puts the cursor in the first field of a form, but only where there is a mouse and keyboard: on a
 * touch screen it would raise the keyboard over the page before it has been read. The page is
 * not scrolled to the field: on a low window the heading stays in sight.
 */
export function useDesktopFocus(name: string) {
    useEffect(() => {
        if (window.matchMedia?.('(hover: hover) and (pointer: fine)').matches) {
            document.querySelector<HTMLElement>(`input[name="${name}"]`)?.focus({ preventScroll: true });
        }
    }, [name]);
}
