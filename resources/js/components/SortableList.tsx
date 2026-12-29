import { useRef, useState, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { IconButton } from './IconButton';

export function moved<T>(items: T[], from: number, to: number): T[] {
    const next = [...items];
    const [item] = next.splice(from, 1);
    next.splice(to, 0, item);

    return next;
}

/**
 * A list put in order by hand: by dragging the grip, with the arrows on it, or with the
 * buttons beside each entry. Escape lets go of a drag.
 */
export function SortableList<T>({
    label,
    items,
    keyOf,
    nameOf,
    onReorder,
    disabled = false,
    children,
}: {
    label: string;
    items: T[];
    keyOf: (item: T) => string;
    /** What an entry is called in the labels of its controls. */
    nameOf: (item: T, index: number) => string;
    onReorder: (items: T[]) => void;
    disabled?: boolean;
    children: (item: T, index: number) => ReactNode;
}) {
    const t = useT();
    const list = useRef<HTMLOListElement>(null);
    const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
    const [said, setSaid] = useState('');

    const move = (from: number, to: number, focus?: string) => {
        if (to < 0 || to >= items.length || from === to) return;
        onReorder(moved(items, from, to));
        setSaid(t('sort.moved', { position: to + 1, total: items.length }));
        if (focus) {
            window.requestAnimationFrame(() =>
                list.current?.querySelector<HTMLElement>(`[data-sort="${focus}"]`)?.focus(),
            );
        }
    };

    const start = (event: React.PointerEvent, from: number) => {
        if (disabled || event.button !== 0) return;
        event.preventDefault();
        let to = from;
        const over = (next: PointerEvent) => {
            const rows = [...(list.current?.children ?? [])] as HTMLElement[];
            const at = rows.findIndex((row) => next.clientY < row.getBoundingClientRect().bottom);
            to = at < 0 ? rows.length - 1 : at;
            setDrag({ from, to });
        };
        const end = () => {
            window.removeEventListener('pointermove', over);
            window.removeEventListener('pointerup', drop);
            window.removeEventListener('pointercancel', end);
            window.removeEventListener('keydown', escape, true);
            setDrag(null);
        };
        const drop = () => {
            end();
            move(from, to);
        };
        const escape = (pressed: KeyboardEvent) => {
            if (pressed.key !== 'Escape') return;
            pressed.preventDefault();
            pressed.stopPropagation();
            end();
        };
        setDrag({ from, to });
        window.addEventListener('pointermove', over);
        window.addEventListener('pointerup', drop);
        window.addEventListener('pointercancel', end);
        window.addEventListener('keydown', escape, true);
    };

    return (
        <>
            <ol ref={list} className="sortable" aria-label={label}>
                {items.map((item, index) => {
                    const key = keyOf(item);
                    const name = nameOf(item, index);
                    const state = drag?.from === index ? ' dragged' : drag?.to === index ? ' drop-here' : '';

                    return (
                        <li key={key} className={`sortable-item${state}`}>
                            <div className="sortable-controls">
                                <IconButton
                                    type="button"
                                    icon="drag"
                                    label={t('sort.grip', { name })}
                                    align="start"
                                    className="control-button sortable-grip"
                                    data-sort={`${key}-grip`}
                                    disabled={disabled}
                                    onPointerDown={(event) => start(event, index)}
                                    onKeyDown={(event) => {
                                        if (event.key !== 'ArrowUp' && event.key !== 'ArrowDown') return;
                                        event.preventDefault();
                                        move(index, index + (event.key === 'ArrowUp' ? -1 : 1), `${key}-grip`);
                                    }}
                                />
                                <IconButton
                                    type="button"
                                    icon="move-up"
                                    label={t('sort.up', { name })}
                                    data-sort={`${key}-up`}
                                    disabled={disabled || index === 0}
                                    onClick={() => move(index, index - 1, index > 1 ? `${key}-up` : `${key}-grip`)}
                                />
                                <IconButton
                                    type="button"
                                    icon="move-down"
                                    label={t('sort.down', { name })}
                                    data-sort={`${key}-down`}
                                    disabled={disabled || index === items.length - 1}
                                    onClick={() =>
                                        move(index, index + 1, index < items.length - 2 ? `${key}-down` : `${key}-grip`)
                                    }
                                />
                            </div>
                            <div className="sortable-body">{children(item, index)}</div>
                        </li>
                    );
                })}
            </ol>
            <p role="status" className="sr-only">
                {said}
            </p>
        </>
    );
}
