/** Days of the feed, cut in the reader's time zone. Calendar dates are `YYYY-MM-DD` text. */
import { addDays, weekday } from '../../lib/date';

/** The day `at` falls on in `zone`. A zone the browser does not know counts as UTC. */
export function dayIn(at: string, zone: string): string {
    let parts: Intl.DateTimeFormatPart[];
    try {
        parts = new Intl.DateTimeFormat('en-US', {
            timeZone: zone,
            year: 'numeric',
            month: '2-digit',
            day: '2-digit',
        }).formatToParts(new Date(at));
    } catch {
        return at.slice(0, 10);
    }
    const part = (type: Intl.DateTimeFormatPartTypes) => parts.find((it) => it.type === type)?.value ?? '';

    return `${part('year')}-${part('month')}-${part('day')}`;
}

/** The Monday of the week `day` is in. */
export const weekStart = (day: string) => addDays(day, -weekday(day));

/** A calendar date in words, which no zone moves. */
export const dayName = (day: string, locale: string) =>
    new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'full', timeZone: 'UTC' }).format(
        new Date(`${day}T00:00:00Z`),
    );
