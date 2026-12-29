import { usePage } from '@inertiajs/react';
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';

import { addDays, addMonths, clampDate, isoDate, parseDate, today, utcDate, weekday } from '../lib/date';
import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';

export type CalendarView = 'days' | 'months' | 'years';

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, index) => from + index);

/** Days, months and years of one calendar date. Rendered in the browser only, inside the date picker. */
export function Calendar({
    value,
    min,
    max,
    marked,
    focusOnOpen = true,
    onSelect,
}: {
    value: string;
    min: string;
    max: string;
    /** Days with something on them. */
    marked?: string[];
    /** A calendar that is part of the page leaves the focus where it is. */
    focusOnOpen?: boolean;
    onSelect: (value: string) => void;
}) {
    const t = useT();
    const locale = usePage().props.locale.replace('_', '-');
    const chosen = parseDate(value) ? value : null;
    // Without a date the year comes first: birth dates are far back.
    const [view, setView] = useState<CalendarView>(chosen ? 'days' : 'years');
    const [cursor, setCursor] = useState(() => clampDate(chosen ?? addMonths(today(), -25 * 12), min, max));
    const grid = useRef<HTMLDivElement>(null);
    // Focus follows the cursor after keys and view changes, not after the arrow buttons.
    const follow = useRef(focusOnOpen);
    const { year, month } = parseDate(cursor)!;

    useEffect(() => {
        if (follow.current) grid.current?.querySelector<HTMLElement>('[tabindex="0"]')?.focus();
        follow.current = false;
    }, [cursor, view]);

    const go = (next: string, focus = true) => {
        follow.current = focus;
        setCursor(clampDate(next, min, max));
    };
    const open = (next: CalendarView) => {
        follow.current = true;
        setView(next);
    };
    const format = (date: string, options: Intl.DateTimeFormatOptions) => {
        const parts = parseDate(date)!;
        return new Intl.DateTimeFormat(locale, { ...options, timeZone: 'UTC' }).format(
            utcDate(parts.year, parts.month, parts.day),
        );
    };

    const onKeyDown = (event: KeyboardEvent) => {
        const columns = view === 'days' ? 7 : view === 'months' ? 3 : 4;
        const step = (amount: number) =>
            view === 'days' ? addDays(cursor, amount) : addMonths(cursor, amount * (view === 'months' ? 1 : 12));
        const next: Record<string, () => string> = {
            ArrowLeft: () => step(-1),
            ArrowRight: () => step(1),
            ArrowUp: () => step(-columns),
            ArrowDown: () => step(columns),
        };

        if (view === 'days') {
            next.Home = () => addDays(cursor, -weekday(cursor));
            next.End = () => addDays(cursor, 6 - weekday(cursor));
            next.PageUp = () => addMonths(cursor, event.shiftKey ? -12 : -1);
            next.PageDown = () => addMonths(cursor, event.shiftKey ? 12 : 1);
        }

        if (next[event.key]) {
            event.preventDefault();
            go(next[event.key]());
        }
    };

    const first = isoDate(year, month, 1);
    const days = range(0, parseDate(addDays(addMonths(first, 1), -1))!.day - 1).map((offset) => addDays(first, offset));
    const outside = (from: string, to: string) => to < min || from > max;
    const page = view === 'days' ? 1 : view === 'months' ? 12 : 0;

    return (
        <div className="calendar">
            <div className="calendar-head">
                {page > 0 && (
                    <IconButton
                        icon="back"
                        label={t(view === 'days' ? 'date.previous_month' : 'date.previous_year')}
                        align="start"
                        disabled={view === 'days' ? first <= min : year <= parseDate(min)!.year}
                        onClick={() => go(addMonths(cursor, -page), false)}
                    />
                )}
                <div className="flex flex-1 justify-center gap-1">
                    <button
                        type="button"
                        className="calendar-title"
                        aria-label={`${t('date.choose_month')}: ${format(cursor, { month: 'long' })}`}
                        aria-pressed={view === 'months'}
                        onClick={() => open(view === 'months' ? 'days' : 'months')}
                    >
                        <AppIcon name="calendar" size="sm" />
                        {format(cursor, { month: 'long' })}
                        <AppIcon name="expand" size="sm" />
                    </button>
                    <button
                        type="button"
                        className="calendar-title"
                        aria-label={`${t('date.choose_year')}: ${year}`}
                        aria-pressed={view === 'years'}
                        onClick={() => open(view === 'years' ? 'days' : 'years')}
                    >
                        <AppIcon name="calendar" size="sm" />
                        {year}
                        <AppIcon name="expand" size="sm" />
                    </button>
                </div>
                {page > 0 && (
                    <IconButton
                        icon="forward"
                        label={t(view === 'days' ? 'date.next_month' : 'date.next_year')}
                        align="end"
                        disabled={view === 'days' ? addMonths(first, 1) > max : year >= parseDate(max)!.year}
                        onClick={() => go(addMonths(cursor, page), false)}
                    />
                )}
            </div>

            <div ref={grid} onKeyDown={onKeyDown}>
                {view === 'days' && (
                    <div role="group" aria-label={format(cursor, { month: 'long', year: 'numeric' })} className="days">
                        {range(1, 7).map((day) => (
                            <span key={day} aria-hidden="true" className="weekday">
                                {format(isoDate(2024, 1, day), { weekday: 'narrow' })}
                            </span>
                        ))}
                        {range(1, weekday(first)).map((blank) => (
                            <span key={`blank-${blank}`} />
                        ))}
                        {days.map((date) => (
                            <button
                                key={date}
                                type="button"
                                className={marked?.includes(date) ? 'cell cell-marked' : 'cell'}
                                data-date={date}
                                tabIndex={date === cursor ? 0 : -1}
                                aria-label={
                                    marked?.includes(date)
                                        ? t('date.marked', { date: format(date, { dateStyle: 'full' }) })
                                        : format(date, { dateStyle: 'full' })
                                }
                                aria-pressed={date === chosen}
                                aria-current={date === today() ? 'date' : undefined}
                                disabled={outside(date, date)}
                                onClick={() => onSelect(date)}
                            >
                                {parseDate(date)!.day}
                            </button>
                        ))}
                    </div>
                )}

                {view === 'months' && (
                    <div role="group" aria-label={t('date.choose_month')} className="months">
                        {range(1, 12).map((number) => (
                            <button
                                key={number}
                                type="button"
                                className="cell"
                                tabIndex={number === month ? 0 : -1}
                                aria-pressed={number === month}
                                disabled={outside(
                                    isoDate(year, number, 1),
                                    addDays(addMonths(isoDate(year, number, 1), 1), -1),
                                )}
                                onClick={() => {
                                    go(addMonths(cursor, number - month));
                                    open('days');
                                }}
                            >
                                <AppIcon name="calendar" size="sm" />
                                {format(isoDate(year, number, 1), { month: 'short' })}
                            </button>
                        ))}
                    </div>
                )}

                {view === 'years' && (
                    <div role="group" aria-label={t('date.choose_year')} className="years">
                        {range(parseDate(min)!.year, parseDate(max)!.year).map((number) => (
                            <button
                                key={number}
                                type="button"
                                className="cell"
                                tabIndex={number === year ? 0 : -1}
                                aria-pressed={number === year}
                                onClick={() => {
                                    go(addMonths(cursor, (number - year) * 12));
                                    open('months');
                                }}
                            >
                                <AppIcon name="calendar" size="sm" />
                                {number}
                            </button>
                        ))}
                    </div>
                )}
            </div>
        </div>
    );
}
