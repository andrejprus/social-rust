import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from 'react';

import { useCloseOnVisit, useDismiss } from '../lib/control';
import { AppIcon, type IconName } from './AppIcon';
import { Tooltip } from './Tooltip';

/**
 * A button that opens a panel with ordinary content: unlike a menu it is read and tabbed
 * through. On phones the panel is a sheet at the bottom of the screen.
 */
export function Disclosure({
    label,
    icon,
    triggerClass = 'btn-round',
    panelClass = '',
    className = '',
    align = 'end',
    trigger,
    children,
}: {
    label: string;
    icon: IconName;
    triggerClass?: string;
    panelClass?: string;
    className?: string;
    /** Which edge of the button the panel hangs from on wider screens. */
    align?: 'start' | 'end';
    /** Shown beside the icon. */
    trigger?: ReactNode;
    children: ReactNode;
}) {
    const id = useId();
    const root = useRef<HTMLDivElement>(null);
    const button = useRef<HTMLButtonElement>(null);
    const panel = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const close = useCallback(() => setOpen(false), []);

    useCloseOnVisit(close);
    useDismiss(root, open, close);

    useEffect(() => {
        if (open) panel.current?.querySelector<HTMLElement>('[data-autofocus]')?.focus();
    }, [open]);

    return (
        <div
            ref={root}
            className={`relative ${className}`}
            onKeyDown={(event) => {
                if (open && event.key === 'Escape') {
                    event.preventDefault();
                    event.stopPropagation();
                    close();
                    button.current?.focus();
                }
            }}
        >
            <Tooltip text={label} align={align}>
                <button
                    ref={button}
                    type="button"
                    className={triggerClass}
                    aria-label={label}
                    aria-expanded={open}
                    aria-controls={id}
                    onClick={(event) => {
                        // Safari gives a clicked button no focus, and Escape has to reach the panel.
                        event.currentTarget.focus();
                        setOpen(!open);
                    }}
                >
                    <AppIcon name={icon} />
                    {trigger}
                </button>
            </Tooltip>
            <div
                ref={panel}
                id={id}
                role="group"
                aria-label={label}
                className={`popover ${align === 'start' ? 'popover-start' : ''} ${panelClass}`}
                hidden={!open}
            >
                {open && children}
            </div>
        </div>
    );
}
