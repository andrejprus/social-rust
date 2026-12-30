import { useCallback, useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';

import { useDismiss } from '../lib/control';
import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { ClearButton, errorId, FieldShell } from './FieldShell';
import { Spinner } from './Loading';

export interface Option {
    value: string;
    label: string;
    icon: IconName;
}

/** A drop-down list: the button keeps the focus, the arrows move through the list. */
export function Select({
    label,
    name,
    value,
    options,
    onChange,
    error,
    icon,
    disabled = false,
    busy = false,
}: {
    label: string;
    name?: string;
    value: string;
    options: Option[];
    onChange: (value: string) => void;
    error?: string;
    icon: IconName;
    disabled?: boolean;
    /** While the choice is being saved. */
    busy?: boolean;
}) {
    const t = useT();
    const id = useId();
    const root = useRef<HTMLDivElement>(null);
    const button = useRef<HTMLButtonElement>(null);
    const list = useRef<HTMLUListElement>(null);
    const typed = useRef({ text: '', at: 0 });
    const [open, setOpen] = useState(false);
    const [active, setActive] = useState(0);
    const selected = options.find((option) => option.value === value);
    const close = useCallback(() => setOpen(false), []);

    useDismiss(root, open, close);

    useEffect(() => {
        if (open) list.current?.children[active]?.scrollIntoView?.({ block: 'nearest' });
    }, [open, active]);

    const show = (index?: number) => {
        setActive(
            index ??
                Math.max(
                    0,
                    options.findIndex((option) => option.value === value),
                ),
        );
        setOpen(true);
    };
    const choose = (index: number) => {
        onChange(options[index].value);
        setOpen(false);
        button.current?.focus();
    };
    const move = (index: number) => setActive(Math.min(options.length - 1, Math.max(0, index)));

    const onKeyDown = (event: KeyboardEvent) => {
        const { key } = event;

        if (key === 'Tab') return close();

        if (key.length === 1 && key !== ' ' && !event.ctrlKey && !event.metaKey) {
            const now = Date.now();
            const text = (now - typed.current.at < 600 ? typed.current.text : '') + key.toLocaleLowerCase();
            typed.current = { text, at: now };
            const found = options.findIndex((option) => option.label.toLocaleLowerCase().startsWith(text));
            if (found >= 0) show(found);
        } else if (!open && ['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(key)) {
            show();
        } else if (open && key === 'ArrowDown') {
            move(active + 1);
        } else if (open && key === 'ArrowUp') {
            move(active - 1);
        } else if (open && key === 'Home') {
            move(0);
        } else if (open && key === 'End') {
            move(options.length - 1);
        } else if (open && (key === 'Enter' || key === ' ')) {
            choose(active);
        } else if (open && key === 'Escape') {
            event.stopPropagation();
            close();
        } else {
            return;
        }

        event.preventDefault();
    };

    return (
        <FieldShell id={id} label={label} error={error}>
            <div className="popup-anchor" ref={root}>
                <div className="control">
                    <AppIcon name={icon} className="control-icon" />
                    <button
                        ref={button}
                        id={id}
                        type="button"
                        role="combobox"
                        className="input select-button"
                        disabled={disabled || busy}
                        aria-busy={busy || undefined}
                        aria-haspopup="listbox"
                        aria-expanded={open}
                        aria-controls={`${id}-list`}
                        aria-activedescendant={open ? `${id}-${active}` : undefined}
                        aria-invalid={error ? true : undefined}
                        aria-describedby={error ? errorId(id) : undefined}
                        onClick={() => {
                            // Safari does not focus a clicked button, and the keys are read here.
                            button.current?.focus();
                            if (open) close();
                            else show();
                        }}
                        onKeyDown={onKeyDown}
                    >
                        <span className="truncate">{selected?.label ?? t('select.placeholder')}</span>
                        {busy ? <Spinner /> : <AppIcon name="expand" />}
                    </button>
                    {/* Only a list with an empty choice can be cleared. */}
                    {value !== '' && !disabled && options.some((option) => option.value === '') && (
                        <ClearButton
                            label={label}
                            onClick={() => {
                                onChange('');
                                close();
                                button.current?.focus();
                            }}
                        />
                    )}
                </div>
                <ul
                    ref={list}
                    id={`${id}-list`}
                    role="listbox"
                    aria-labelledby={`${id}-label`}
                    className="popup options"
                    hidden={!open}
                >
                    {options.map((option, index) => (
                        <li
                            key={option.value}
                            id={`${id}-${index}`}
                            role="option"
                            aria-selected={option.value === value}
                            className={index === active ? 'option is-active' : 'option'}
                            onPointerDown={(event) => event.preventDefault()}
                            onPointerMove={() => setActive(index)}
                            onClick={() => choose(index)}
                        >
                            <AppIcon name={option.icon} />
                            <span className="flex-1">{option.label}</span>
                            {option.value === value && <AppIcon name="check" />}
                        </li>
                    ))}
                </ul>
                {name && <input type="hidden" name={name} value={value} />}
            </div>
        </FieldShell>
    );
}
