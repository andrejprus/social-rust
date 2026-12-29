import { addDays, today } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { DatePicker } from '../DatePicker';
import { Select } from '../Select';
import { Field } from '../ui';
import { maskTime, zones } from './zones';

export interface Wall {
    date: string;
    time: string;
    zone: string;
}

/** A year and a day ahead at most, as the server keeps it. */
const MAX_DAYS = 366;

export const deviceZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';

/** A day, a time of day and the zone they are meant in. */
export function MomentFields({
    value,
    onChange,
    errors,
}: {
    value: Wall;
    onChange: (value: Wall) => void;
    errors: Partial<Record<keyof Wall, string>>;
}) {
    const t = useT();

    return (
        <>
            <DatePicker
                label={t('schedule.date')}
                icon="calendar"
                value={value.date}
                onChange={(date) => onChange({ ...value, date })}
                min={today()}
                max={addDays(today(), MAX_DAYS)}
                error={errors.date}
            />
            <Field
                label={t('schedule.time')}
                icon="clock"
                value={value.time}
                inputMode="numeric"
                autoComplete="off"
                maxLength={5}
                placeholder={t('schedule.time_format')}
                onChange={(event) => onChange({ ...value, time: maskTime(event.target.value) })}
                error={errors.time}
            />
            <Select
                label={t('schedule.zone')}
                icon="everyone"
                value={value.zone}
                options={zones(value.zone).map((name) => ({ value: name, label: name, icon: 'everyone' }))}
                onChange={(zone) => onChange({ ...value, zone })}
                error={errors.zone}
            />
        </>
    );
}
