import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from 'react';

import { clearControl, useDismiss } from '../lib/control';
import { maskDate, padDate, parseDate, today } from '../lib/date';
import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { Calendar } from './Calendar';
import { ClearButton, describedBy, FieldShell } from './FieldShell';
import { IconButton } from './IconButton';

/**
 * A calendar date, typed or picked. The value is `YYYY-MM-DD`; unfinished or wrong text is
 * passed on as written, so it is never silently saved as "no date".
 */
export function DatePicker({
    label,
    icon,
    name,
    value,
    onChange,
    error,
    autoComplete,
    min = '1900-01-01',
    max,
    disabled = false,
    hint,
}: {
    label: string;
    icon: IconName;
    name?: string;
    value: string;
    onChange: (value: string) => void;
    error?: string;
    autoComplete?: string;
    min?: string;
    /** The visitor's today when left out. */
    max?: string;
    disabled?: boolean;
    hint?: ReactNode;
}) {
    const t = useT();
    const id = useId();
    const root = useRef<HTMLDivElement>(null);
    const input = useRef<HTMLInputElement>(null);
    const toggle = useRef<HTMLButtonElement>(null);
    const [open, setOpen] = useState(false);
    const [left, setLeft] = useState(false);
    const close = useCallback(() => setOpen(false), []);

    useDismiss(root, open, close);

    const problem = (text: string) => {
        const last = max ?? today();

        if (!parseDate(text)) return t('date.invalid');
        if (text < min) return t('date.too_early', { date: min });
        if (text > last) return t('date.too_late', { date: last });
    };
    const refuses = useRef(problem);
    refuses.current = problem;

    // A form with a wrong date is not sent: the field says why and takes the focus.
    useEffect(() => {
        const field = input.current!;
        const check = (event: Event) => {
            const text = padDate(field.value);
            if (text === '' || !refuses.current(text)) return;
            event.preventDefault();
            event.stopPropagation();
            field.focus();
            setLeft(true);
        };
        const form = field.form;
        form?.addEventListener('submit', check);

        return () => form?.removeEventListener('submit', check);
    }, []);
    const message = error ?? (left && value !== '' ? problem(value) : undefined);

    return (
        <FieldShell id={id} label={label} error={message} hint={hint}>
            <div
                className="popup-anchor"
                ref={root}
                onKeyDown={(event) => {
                    if (open && event.key === 'Escape') {
                        event.preventDefault();
                        event.stopPropagation();
                        close();
                        toggle.current?.focus();
                    }
                }}
            >
                <div className="control">
                    <AppIcon name={icon} className="control-icon" />
                    <input
                        ref={input}
                        id={id}
                        name={name}
                        type="text"
                        inputMode="numeric"
                        className="input"
                        autoComplete={autoComplete}
                        placeholder={t('date.format')}
                        disabled={disabled}
                        value={value}
                        aria-invalid={message ? true : undefined}
                        aria-describedby={describedBy(id, hint, message)}
                        onChange={(event) => {
                            const text = event.target.value;
                            // Deleting must not bring a dash straight back.
                            onChange(text.length < value.length ? text : maskDate(text));
                        }}
                        onKeyDown={(event) => {
                            // Enter sends the form without a blur.
                            if (event.key === 'Enter' && padDate(value) !== value) onChange(padDate(value));
                        }}
                        onFocus={() => setLeft(false)}
                        onBlur={() => {
                            setLeft(true);
                            if (padDate(value) !== value) onChange(padDate(value));
                        }}
                    />
                    {value !== '' && !disabled && (
                        <ClearButton label={label} onClick={() => clearControl(input.current)} />
                    )}
                    <IconButton
                        ref={toggle}
                        icon="calendar"
                        label={t('date.open')}
                        align="end"
                        disabled={disabled}
                        aria-haspopup="dialog"
                        aria-expanded={open}
                        onClick={() => setOpen(!open)}
                    />
                </div>
                {open && (
                    <div role="dialog" aria-label={`${t('date.choose')}: ${label}`} className="popup">
                        <Calendar
                            value={value}
                            min={min}
                            max={max ?? today()}
                            onSelect={(date) => {
                                onChange(date);
                                setLeft(false);
                                close();
                                toggle.current?.focus();
                            }}
                        />
                    </div>
                )}
            </div>
        </FieldShell>
    );
}
