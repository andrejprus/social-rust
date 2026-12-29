/** Time zones and times of day, for the schedule. */

/** Puts the colon into typed digits; anything else stays as it was written. */
export function maskTime(text: string) {
    return text
        .replace(/[.hH ]/g, ':')
        .replace(/^(\d{2})(\d)/, '$1:$2')
        .slice(0, 5);
}

export const validTime = (time: string) => /^([01]\d|2[0-3]):[0-5]\d$/.test(time);

/** Every zone the browser knows, with the one in use even if it does not list it. */
export function zones(current: string): string[] {
    const known = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : [];

    return [...new Set([current, 'UTC', ...known])].sort((a, b) => a.localeCompare(b));
}

/** How many minutes `zone` is ahead of UTC at the moment `at`. */
export function offsetMinutes(zone: string, at: string) {
    const moment = new Date(at);
    const parts = new Intl.DateTimeFormat('en-US', {
        timeZone: zone,
        hourCycle: 'h23',
        year: 'numeric',
        month: 'numeric',
        day: 'numeric',
        hour: 'numeric',
        minute: 'numeric',
        second: 'numeric',
    }).formatToParts(moment);
    const part = (type: string) => Number(parts.find((it) => it.type === type)?.value);
    const wall = Date.UTC(part('year'), part('month') - 1, part('day'), part('hour'), part('minute'), part('second'));

    return Math.round((wall - moment.getTime()) / 60000);
}
