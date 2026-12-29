import { useCallback, useId, useRef, useState } from 'react';

import { clearControl, useDismiss } from '../lib/control';
import { maskDate, padDate, parseDate, today } from '../lib/date';
import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { Calendar } from './Calendar';
import { ClearButton, errorId, FieldShell } from './FieldShell';

/**
 * A calendar date, typed or picked. The value is `YYYY-MM-DD`; unfinished or wrong text is
 * passed on as written, so it is never silently saved as "no date".
 */
export function DatePicker({
    label,
    name,
    value,
    onChange,
    error,
    autoComplete,
    min = '1900-01-01',
    max,
    disabled = false,
}: {
    label: string;
    name?: string;
    value: string;
    onChange: (value: string) => void;
    error?: string;
    autoComplete?: string;
    min?: string;
    /** The visitor's today when left out. */
    max?: string;
    disabled?: boolean;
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

    const problem = () => {
        const last = max ?? today();

        if (!parseDate(value)) return t('date.invalid');
        if (value < min) return t('date.too_early', { date: min });
        if (value > last) return t('date.too_late', { date: last });
    };
    const message = error ?? (left && value !== '' ? problem() : undefined);

    return (
        <FieldShell id={id} label={label} error={message}>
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
                    <AppIcon name="birthday" className="control-icon" />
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
                        aria-describedby={message ? errorId(id) : undefined}
                        onChange={(event) => {
                            const text = event.target.value;
                            // Deleting must not bring a dash straight back.
                            onChange(text.length < value.length ? text : maskDate(text));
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
                    <button
                        ref={toggle}
                        type="button"
                        className="control-button"
                        disabled={disabled}
                        aria-label={t('date.open')}
                        aria-haspopup="dialog"
                        aria-expanded={open}
                        onClick={() => setOpen(!open)}
                    >
                        <AppIcon name="calendar" />
                    </button>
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
