// Calendar dates as `YYYY-MM-DD` text. All arithmetic is in UTC, so no time zone can shift a day.

const pad = (value: number, length = 2) => String(value).padStart(length, '0');

export const isoDate = (year: number, month: number, day: number) => `${pad(year, 4)}-${pad(month, 2)}-${pad(day)}`;

export function utcDate(year: number, month: number, day: number) {
    const date = new Date(0);
    date.setUTCFullYear(year, month - 1, day);
    return date;
}

const fromUtc = (date: Date) => isoDate(date.getUTCFullYear(), date.getUTCMonth() + 1, date.getUTCDate());

export function parseDate(text: string) {
    const found = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
    if (!found) return null;

    const [year, month, day] = found.slice(1).map(Number);

    return fromUtc(utcDate(year, month, day)) === text ? { year, month, day } : null;
}

/** The day on the visitor's own calendar. */
export function today() {
    const now = new Date();
    return isoDate(now.getFullYear(), now.getMonth() + 1, now.getDate());
}

export function addDays(value: string, days: number) {
    const { year, month, day } = parseDate(value)!;
    return fromUtc(utcDate(year, month, day + days));
}

/** Keeps the day of the month, or takes the last one a shorter month has. */
export function addMonths(value: string, months: number) {
    const { year, month, day } = parseDate(value)!;
    const last = utcDate(year, month + months + 1, 0).getUTCDate();
    return fromUtc(utcDate(year, month + months, Math.min(day, last)));
}

/** Monday is 0. */
export const weekday = (value: string) => {
    const { year, month, day } = parseDate(value)!;
    return (utcDate(year, month, day).getUTCDay() + 6) % 7;
};

export const clampDate = (value: string, min: string, max: string) => (value < min ? min : value > max ? max : value);

/** Puts the dashes into typed or pasted digits; anything else stays as it was written. */
export function maskDate(text: string) {
    return text
        .replace(/[./]/g, '-')
        .replace(/^(\d{4})(\d)/, '$1-$2')
        .replace(/^(\d{4}-\d{2})(\d)/, '$1-$2')
        .slice(0, /^\d{4}-\d{2}-/.test(text) || /^\d{6,}/.test(text) ? 10 : undefined);
}

export function padDate(text: string) {
    const found = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(text.trim());
    return found ? isoDate(Number(found[1]), Number(found[2]), Number(found[3])) : text.trim();
}
