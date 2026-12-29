import { router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { useAction } from '../../lib/action';
import { addDays, parseDate, today } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { RadioGroup } from '../Choice';
import { DatePicker } from '../DatePicker';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { Spinner } from '../Loading';
import { Select } from '../Select';
import { When } from '../When';
import { Button, ErrorText, Field } from '../ui';
import { maskTime, offsetMinutes, validTime, zones } from './zones';

/** What a post already on the schedule was planned for. */
export interface Planned {
    at: string;
    zone: string;
    date: string;
    time: string;
    problem: string | null;
}

interface Check {
    at?: string;
    problem?: 'bad_time' | 'twice' | 'never' | 'unknown_zone' | 'past' | null;
    offsets?: { earlier: string; later: string };
    neighbours?: { id: string; excerpt: string; at: string }[];
    suggestion?: { date: string; time: string } | null;
}

/** A year and a day ahead at most, as the server keeps it. */
const MAX_DAYS = 366;

const deviceZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';

/** Chooses when a post goes out, or moves the time of a scheduled one. */
export function ScheduleDialog({
    post,
    version,
    planned,
    open,
    onClose,
}: {
    post: string;
    version: number;
    planned?: Planned | null;
    open: boolean;
    onClose: () => void;
}) {
    const t = useT();

    return (
        <Dialog open={open} title={t('schedule.title')} icon="calendar" onClose={onClose}>
            <ScheduleForm post={post} version={version} planned={planned} onDone={onClose} />
        </Dialog>
    );
}

function ScheduleForm({
    post,
    version,
    planned,
    onDone,
}: {
    post: string;
    version: number;
    planned?: Planned | null;
    onDone: () => void;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'schedule'>();
    const [date, setDate] = useState(planned?.date ?? '');
    const [time, setTime] = useState(planned?.time ?? '');
    const [zone, setZone] = useState(planned?.zone ?? deviceZone());
    const [fold, setFold] = useState('');
    const [check, setCheck] = useState<Check | null>(null);
    const [checking, setChecking] = useState(false);
    const [failed, setFailed] = useState(false);
    const [attempt, setAttempt] = useState(0);
    const ready = parseDate(date) !== null && validTime(time);

    useEffect(() => {
        setCheck(null);
        setFailed(false);
        if (!ready) return;
        const stop = new AbortController();
        setChecking(true);
        const timer = window.setTimeout(() => {
            const query = new URLSearchParams({ date, time, zone, post, ...(fold ? { fold } : {}) });
            fetch(`/posts/schedule/check?${query}`, {
                headers: { Accept: 'application/json' },
                credentials: 'same-origin',
                signal: stop.signal,
            })
                .then((answer) => (answer.ok ? answer.json() : Promise.reject(new Error())))
                .then((found: Check) => {
                    setCheck(found);
                    setChecking(false);
                })
                .catch(() => {
                    if (stop.signal.aborted) return;
                    setFailed(true);
                    setChecking(false);
                });
        }, 400);

        return () => {
            stop.abort();
            window.clearTimeout(timer);
            setChecking(false);
        };
    }, [date, time, zone, fold, post, ready, attempt]);

    const widens = errors.confirm_widening;
    const send = () =>
        router.put(
            `/posts/${post}/schedule`,
            { version, date, time, zone, fold: fold || null, confirm_widening: Boolean(widens) },
            action.track('schedule', { preserveScroll: true, preserveState: true, onSuccess: onDone }),
        );

    // How far this device's clock is from the chosen zone at that moment.
    const apart = check?.at ? offsetMinutes(deviceZone(), check.at) - offsetMinutes(zone, check.at) : 0;
    const problem = check?.problem && check.problem !== 'twice' ? check.problem : null;

    return (
        <Form title={t('schedule.form')} level={3} onSubmit={send}>
            <DatePicker
                label={t('schedule.date')}
                icon="calendar"
                value={date}
                onChange={setDate}
                min={today()}
                max={addDays(today(), MAX_DAYS)}
                error={errors.date}
            />
            <Field
                label={t('schedule.time')}
                icon="clock"
                value={time}
                inputMode="numeric"
                autoComplete="off"
                maxLength={5}
                placeholder={t('schedule.time_format')}
                onChange={(event) => setTime(maskTime(event.target.value))}
                error={errors.time}
            />
            <Select
                label={t('schedule.zone')}
                icon="everyone"
                value={zone}
                options={zones(zone).map((name) => ({ value: name, label: name, icon: 'everyone' }))}
                onChange={setZone}
                error={errors.zone}
            />

            <div className="form-stack" aria-live="polite">
                {checking && <Spinner label={t('schedule.checking')} />}
                {failed && (
                    <div className="flex flex-wrap items-center gap-2">
                        <p className="field-error">{t('schedule.check_failed')}</p>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            onClick={() => setAttempt(attempt + 1)}
                        >
                            {t('state.retry')}
                        </Button>
                    </div>
                )}
                {problem && <p className="field-error">{t(`schedule.${problem}`)}</p>}
                {check?.at && apart === 0 && <p className="muted">{t('schedule.device_same')}</p>}
                {check?.at && apart !== 0 && (
                    <p className="muted">
                        <When text="schedule.device_time" at={check.at} time />
                    </p>
                )}
                {check?.neighbours && check.neighbours.length > 0 && (
                    <div>
                        <p className="status status-warn">
                            <AppIcon name="error" />
                            {t('schedule.neighbours', { count: check.neighbours.length })}
                        </p>
                        <ul className="rows">
                            {check.neighbours.map((near) => (
                                <li key={near.id} className="row flex-wrap">
                                    <span className="min-w-0 flex-1 break-words">
                                        {near.excerpt || t('posts.no_words')}
                                    </span>
                                    <span className="muted">
                                        <When text="schedule.goes_out" at={near.at} time />
                                    </span>
                                </li>
                            ))}
                        </ul>
                    </div>
                )}
                {check?.suggestion && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="calendar"
                        onClick={() => {
                            setDate(check.suggestion!.date);
                            setTime(check.suggestion!.time);
                        }}
                    >
                        {t('schedule.use_free', { date: check.suggestion.date, time: check.suggestion.time })}
                    </Button>
                )}
            </div>

            {(check?.problem === 'twice' || fold !== '' || errors.fold) && (
                <RadioGroup
                    label={t('schedule.twice')}
                    name="fold"
                    value={fold}
                    options={(['earlier', 'later'] as const).map((value) => ({
                        value,
                        label: t(`schedule.fold_${value}`, { offset: check?.offsets?.[value] ?? '' }),
                        icon: 'clock',
                    }))}
                    onChange={setFold}
                    error={errors.fold}
                />
            )}
            {widens && <p className="field-error">{widens}</p>}
            <ErrorText>{errors.version ?? errors.blocks ?? errors.choice}</ErrorText>
            <Button icon="calendar" busy={action.running === 'schedule'} disabled={!ready}>
                {t(widens ? 'schedule.confirm_widening' : planned ? 'schedule.move' : 'schedule.submit')}
            </Button>
        </Form>
    );
}
