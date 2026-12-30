import { useId, useState, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { Button } from '../ui';

/** A number with its name, and what is to be said about it. */
export function Figure({ label, value, note }: { label: string; value: ReactNode; note?: ReactNode }) {
    return (
        <div className="card-body">
            <dt className="muted">{label}</dt>
            <dd className="text-2xl font-bold tabular-nums">{value}</dd>
            {note && <dd className="muted">{note}</dd>}
        </div>
    );
}

export function Figures({ children }: { children: ReactNode }) {
    return <dl className="grid grid-cols-2 gap-2 md:grid-cols-3">{children}</dl>;
}

/** A table of numbers; the first cell of a row names it. */
export function Numbers({ caption, head, rows }: { caption: string; head: string[]; rows: ReactNode[][] }) {
    return (
        <div className="table-scroll">
            <table className="feed-table">
                <caption>{caption}</caption>
                <thead>
                    <tr>
                        {head.map((name) => (
                            <th key={name} scope="col">
                                {name}
                            </th>
                        ))}
                    </tr>
                </thead>
                <tbody>
                    {rows.map(([first, ...rest], at) => (
                        <tr key={at}>
                            <th scope="row">{first}</th>
                            {rest.map((cell, column) => (
                                <td key={column}>{cell}</td>
                            ))}
                        </tr>
                    ))}
                </tbody>
            </table>
        </div>
    );
}

const HEIGHT = 100;
const STEP = 10;

/**
 * Columns of one number a day. A day that is not over is hatched. The columns are a picture:
 * pointing names a day, and the table behind the button says every one.
 */
export function DayColumns({
    title,
    head,
    days,
}: {
    title: string;
    head: [string, string];
    days: { day: string; value: number | null; partial: boolean }[];
}) {
    const t = useT();
    const id = useId();
    const [pointed, setPointed] = useState<number | null>(null);
    const [listed, setListed] = useState(false);
    const most = Math.max(1, ...days.map((day) => day.value ?? 0));
    const shown = (value: number | null) => value ?? t('insights.hidden');
    const said = (day: { day: string; value: number | null; partial: boolean }) =>
        t(day.partial ? 'insights.day_partial' : 'insights.day_value', { day: day.day, value: shown(day.value) });

    return (
        <figure className="form-stack">
            <figcaption className="font-semibold">{title}</figcaption>
            <svg
                className="day-chart"
                viewBox={`0 0 ${Math.max(1, days.length) * STEP} ${HEIGHT}`}
                preserveAspectRatio="none"
                role="img"
                aria-label={t('insights.chart_label', { title, most })}
                onPointerLeave={() => setPointed(null)}
            >
                <defs>
                    <pattern id={id} width="3" height="3" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
                        <rect className="day-chart-bar" width="1.5" height="3" />
                    </pattern>
                </defs>
                {days.map((day, at) => {
                    const height = ((day.value ?? 0) / most) * HEIGHT;

                    return (
                        <g key={day.day} onPointerEnter={() => setPointed(at)} onClick={() => setPointed(at)}>
                            <rect className="day-chart-hit" x={at * STEP} y="0" width={STEP} height={HEIGHT} />
                            <rect
                                className={day.partial ? 'day-chart-partial' : 'day-chart-bar'}
                                fill={day.partial ? `url(#${id})` : undefined}
                                x={at * STEP + 1}
                                y={HEIGHT - height}
                                width={STEP - 2}
                                height={height}
                            />
                        </g>
                    );
                })}
            </svg>
            <p className="muted" aria-live="polite">
                {pointed !== null && days[pointed]
                    ? said(days[pointed])
                    : t('insights.chart_span', { from: days[0]?.day ?? '', to: days.at(-1)?.day ?? '', most })}
            </p>
            <Button
                type="button"
                variant="secondary"
                icon={listed ? 'collapse' : 'expand'}
                aria-expanded={listed}
                onClick={() => setListed(!listed)}
            >
                {t(listed ? 'insights.hide_table' : 'insights.show_table')}
            </Button>
            {listed && (
                <Numbers
                    caption={title}
                    head={head}
                    rows={days.map((day) => [
                        day.partial ? t('insights.partial_name', { day: day.day }) : day.day,
                        shown(day.value),
                    ])}
                />
            )}
        </figure>
    );
}
