/** Keeping the reader's place while the list around it changes, and moving through it. */
import { useEffect, useLayoutEffect, useRef, type RefObject } from 'react';

const cardsOf = (root: HTMLElement | null) => [...(root?.querySelectorAll<HTMLElement>('[data-post]') ?? [])];

/** The card at the top of the screen. */
export const topCard = (root: HTMLElement | null) =>
    cardsOf(root).find((card) => card.getBoundingClientRect().bottom > 0);

const calm = () => window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ?? false;

export function goTo(card: HTMLElement | undefined) {
    card?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: 'start', behavior: calm() ? 'auto' : 'smooth' });
}

/**
 * Call the returned function before something is added above: the card being read is put back
 * where it was. Nothing moves where the browser already held it.
 */
export function useKeptPlace(root: RefObject<HTMLElement | null>, signature: string) {
    const kept = useRef<{ card: HTMLElement; top: number } | null>(null);

    useLayoutEffect(() => {
        const held = kept.current;
        if (!held || !held.card.isConnected) return;
        kept.current = null;
        const moved = held.card.getBoundingClientRect().top - held.top;
        if (Math.abs(moved) > 1) window.scrollBy(0, moved);
    }, [signature]);

    return () => {
        const card = topCard(root.current);
        kept.current = card ? { card, top: card.getBoundingClientRect().top } : null;
    };
}

/** A picture that arrives late above the screen must not push the reading place down. */
export function useSteadyCards(root: RefObject<HTMLElement | null>, signature: string) {
    useEffect(() => {
        // Browsers with scroll anchoring do this themselves.
        if (typeof ResizeObserver === 'undefined' || window.CSS?.supports?.('overflow-anchor', 'auto')) return;
        const heights = new Map<Element, number>();
        const observer = new ResizeObserver((entries) => {
            for (const { target } of entries) {
                const before = heights.get(target);
                const box = target.getBoundingClientRect();
                heights.set(target, box.height);
                if (before !== undefined && box.bottom <= 0 && box.height !== before) {
                    window.scrollBy(0, box.height - before);
                }
            }
        });
        for (const card of cardsOf(root.current)) observer.observe(card);

        return () => observer.disconnect();
    }, [root, signature]);
}

/** J and K move to the next and the previous post; typing and open windows are left alone. */
export function useCardKeys(root: RefObject<HTMLElement | null>, enabled: boolean) {
    useEffect(() => {
        if (!enabled) return;
        const onKey = (event: KeyboardEvent) => {
            const key = event.key.toLowerCase();
            if ((key !== 'j' && key !== 'k') || event.ctrlKey || event.metaKey || event.altKey) return;
            const target = event.target as HTMLElement | null;
            if (target?.closest?.('input, textarea, select, [contenteditable="true"], [role="menu"], dialog')) return;
            if (document.querySelector('dialog[open]')) return;
            const cards = cardsOf(root.current);
            const at = cards.findIndex((card) => card.contains(document.activeElement));
            const first = cards.findIndex((card) => card.getBoundingClientRect().top >= 0);
            const next = at < 0 ? first : at + (key === 'j' ? 1 : -1);
            if (!cards[next]) return;
            event.preventDefault();
            goTo(cards[next]);
        };
        window.addEventListener('keydown', onKey);

        return () => window.removeEventListener('keydown', onKey);
    }, [root, enabled]);
}
