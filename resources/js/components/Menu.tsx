import { Link } from '@inertiajs/react';
import { useCallback, useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';

import { useCloseOnVisit, useDismiss } from '../lib/control';
import { AppIcon, type IconName } from './AppIcon';
import { ThemeIcon } from './icons';
import { Spinner } from './Loading';
import { Tooltip } from './Tooltip';

export interface MenuItem {
    label: string;
    /** `theme` is the icon that follows the colour theme. */
    icon: IconName | 'theme';
    href?: string;
    onSelect?: () => void;
    className?: string;
    /** `aria-current` of a link. */
    current?: 'page' | 'true';
}

/** A button that opens a list of links and actions. */
export function Menu({
    label,
    icon,
    trigger,
    triggerClass,
    items,
    className = '',
    panelClass = '',
    busy = false,
}: {
    label: string;
    icon: IconName;
    trigger?: ReactNode;
    triggerClass: string;
    items: MenuItem[];
    className?: string;
    panelClass?: string;
    /** What was chosen is still being done. */
    busy?: boolean;
}) {
    const id = useId();
    const root = useRef<HTMLDivElement>(null);
    const button = useRef<HTMLButtonElement>(null);
    const list = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState<false | 'first' | 'last'>(false);
    const close = useCallback(() => setOpen(false), []);
    const entries = () =>
        [...(list.current?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? [])].filter(
            (item) => !item.checkVisibility || item.checkVisibility(),
        );

    useCloseOnVisit(close);
    useDismiss(root, open !== false, close);

    useEffect(() => {
        if (open)
            entries()
                .at(open === 'first' ? 0 : -1)
                ?.focus();
    }, [open]);

    const onKeyDown = (event: KeyboardEvent) => {
        if (!open) {
            if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                event.preventDefault();
                setOpen(event.key === 'ArrowDown' ? 'first' : 'last');
            }
            return;
        }

        const all = entries();
        const at = all.indexOf(document.activeElement as HTMLElement);
        const next: Record<string, number> = {
            ArrowDown: (at + 1) % all.length,
            ArrowUp: (at - 1 + all.length) % all.length,
            Home: 0,
            End: all.length - 1,
        };

        if (event.key in next) {
            event.preventDefault();
            all[next[event.key]]?.focus();
        } else if (event.key === 'Escape' || event.key === 'Tab') {
            if (event.key === 'Escape') {
                event.preventDefault();
                event.stopPropagation();
            }
            close();
            button.current?.focus();
        }
    };

    return (
        <div className={`relative ${className}`} ref={root} onKeyDown={onKeyDown}>
            <Tooltip text={label} align="end">
                <button
                    ref={button}
                    type="button"
                    className={triggerClass}
                    aria-haspopup="menu"
                    aria-expanded={open !== false}
                    aria-controls={id}
                    aria-busy={busy || undefined}
                    // Not `disabled`, which would drop the focus the menu has just given back.
                    aria-disabled={busy || undefined}
                    onClick={() => !busy && setOpen(open ? false : 'first')}
                >
                    <span className="sr-only">{label}</span>
                    {busy ? <Spinner /> : <span aria-hidden="true">{trigger}</span>}
                    <AppIcon name={icon} className="menu-icon" />
                </button>
            </Tooltip>
            <div ref={list} id={id} role="menu" aria-label={label} className={`popover ${panelClass}`} hidden={!open}>
                {items.map((item) => {
                    const content = (
                        <>
                            {item.icon === 'theme' ? <ThemeIcon /> : <AppIcon name={item.icon} />}
                            <span className="truncate">{item.label}</span>
                        </>
                    );
                    const shared = {
                        role: 'menuitem',
                        tabIndex: -1,
                        className: `nav-row ${item.className ?? ''}`,
                    };

                    return item.href ? (
                        <Link key={item.label} href={item.href} aria-current={item.current} onClick={close} {...shared}>
                            {content}
                        </Link>
                    ) : (
                        <button
                            key={item.label}
                            type="button"
                            aria-current={item.current}
                            onClick={() => {
                                close();
                                button.current?.focus();
                                item.onSelect?.();
                            }}
                            {...shared}
                        >
                            {content}
                        </button>
                    );
                })}
            </div>
        </div>
    );
}
