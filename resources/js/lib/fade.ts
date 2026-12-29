import { usePage } from '@inertiajs/react';
import { useLayoutEffect, type RefObject } from 'react';

export const FADE_MS = 200;
export const REDUCED_FADE_MS = 150;

// The page on screen. Every page brings its own layout, so this outlives them.
let shown: { page: string; area: string } | null = null;

/**
 * The one page transition: the content of a new page fades in, however it was reached. The first
 * page and another visit of the same one (a saved form, a filter) stay as they are. Between pages
 * of one area only its `data-fade-panel` changes, so the frame around it is not faded again.
 */
export function usePageFade(content: RefObject<HTMLElement | null>) {
    const { component, url } = usePage();
    const path = url.split(/[?#]/)[0];

    useLayoutEffect(() => {
        const page = `${component}:${path}`;
        const previous = shown;
        if (previous?.page === page) return;
        const area = path.split('/')[1] ?? '';
        shown = { page, area };
        if (!previous) return;

        const root = content.current;
        const panel = previous.area === area ? root?.querySelector<HTMLElement>('[data-fade-panel]') : null;
        const reduced = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
        (panel ?? root)?.animate?.([{ opacity: reduced ? 0.6 : 0 }, { opacity: 1 }], {
            duration: reduced ? REDUCED_FADE_MS : FADE_MS,
            easing: 'ease-out',
        });
    }, [component, path, content]);
}
