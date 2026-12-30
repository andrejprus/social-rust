import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Checkbox, Switch } from '../../components/Choice';
import { Form, FormCard } from '../../components/Form';
import { Spinner } from '../../components/Loading';
import { ListAudienceFields, type ListAudience } from '../../components/ListAudienceFields';
import { presenceIcons } from '../../components/PresenceMark';
import { PersonRow } from '../../components/PersonRow';
import { Select } from '../../components/Select';
import { Button, EmptyState, Field } from '../../components/ui';
import { When } from '../../components/When';
import { inSettings } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { CircleSummary, PersonSummary } from '../../types';

interface Settings {
    audience: ListAudience;
    circles: number[];
    scheduleEnabled: boolean;
    scheduleDays: number;
    scheduleFrom: number;
    scheduleTo: number;
    timezone: string | null;
}

interface Device {
    current: boolean;
    device: { id: string; browser: string; os: string; hidden: boolean; live: boolean };
}

const reasonIcons: Record<string, IconName> = {
    meeting: 'calendar',
    lunch: 'food',
    focus: 'goals',
    commute: 'trips',
    vacation: 'places',
    sick: 'heart',
    family: 'home',
};

const statusIcons = {
    '': 'refresh',
    online: presenceIcons.online,
    busy: presenceIcons.busy,
    away: presenceIcons.away,
    invisible: 'hide',
} as const satisfies Record<string, IconName>;

const clock = (minutes: number) =>
    `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;

/** Every half hour, and the saved time where it is none of them. */
const times = (saved: number) =>
    [...new Set([...Array.from({ length: 48 }, (_, at) => at * 30), saved])]
        .sort((a, b) => a - b)
        .map((minutes) => ({ value: String(minutes), label: clock(minutes), icon: 'clock' as const }));

const zones = () => (typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone') : []);

export default function PresenceSettings({
    settings,
    manual,
    devices,
    excluded,
    candidates,
    circles,
    reasons,
    holds,
}: {
    settings: Settings;
    manual: { status: string | null; reason: string | null; until: string | null };
    devices: Device[];
    excluded: PersonSummary[];
    candidates: PersonSummary[];
    circles: CircleSummary[];
    reasons: string[];
    holds: number[];
}) {
    const t = useT();
    const action = useAction<string>();
    const by = useForm({ status: manual.status ?? '', reason: manual.reason ?? '', minutes: 0 });
    const form = useForm({
        audience: settings.audience,
        circles: settings.circles,
        schedule_enabled: settings.scheduleEnabled,
        schedule_days: settings.scheduleDays,
        schedule_from: settings.scheduleFrom,
        schedule_to: settings.scheduleTo,
        timezone: settings.timezone ?? 'UTC',
    });
    const [person, setPerson] = useState('');
    const [handle, setHandle] = useState('');
    const { errors } = usePage().props;
    const { setData } = form;

    // Until a zone is saved, the browser's own is offered. The server does not know it.
    useEffect(() => {
        if (!settings.timezone) setData('timezone', Intl.DateTimeFormat().resolvedOptions().timeZone);
    }, [settings.timezone, setData]);

    const names = zones();
    const offered = names.includes(form.data.timezone) ? names : [form.data.timezone, ...names];
    const named = by.data.status === 'busy' || by.data.status === 'away';

    return (
        <>
            <p className="muted">{t('presence.intro')}</p>

            <FormCard
                title={t('presence.status_title')}
                icon="circle-dot"
                onSubmit={() => by.put('/settings/presence/status', { preserveScroll: true })}
            >
                <Select
                    label={t('presence.status')}
                    name="status"
                    icon={statusIcons[by.data.status as keyof typeof statusIcons] ?? 'refresh'}
                    value={by.data.status}
                    options={Object.entries(statusIcons).map(([value, icon]) => ({
                        value,
                        label: t(`presence.manual_${value || 'automatic'}` as Key),
                        icon,
                    }))}
                    onChange={(value) => by.setData('status', value)}
                    error={by.errors.status}
                />
                {named && (
                    <Select
                        label={t('presence.reason')}
                        name="reason"
                        icon={reasonIcons[by.data.reason] ?? 'about'}
                        value={by.data.reason}
                        options={[
                            { value: '', label: t('presence.reason_none'), icon: 'about' as const },
                            ...reasons.map((value) => ({
                                value,
                                label: t(`presence.reason_${value}` as Key),
                                icon: reasonIcons[value] ?? 'about',
                            })),
                        ]}
                        onChange={(value) => by.setData('reason', value)}
                    />
                )}
                {by.data.status !== '' && (
                    <Select
                        label={t('presence.hold')}
                        name="minutes"
                        icon="clock"
                        value={String(by.data.minutes)}
                        options={holds.map((minutes) => ({
                            value: String(minutes),
                            label: t(`presence.hold_${minutes}` as Key),
                            icon: 'clock' as const,
                        }))}
                        onChange={(value) => by.setData('minutes', Number(value))}
                    />
                )}
                {manual.status && manual.until && (
                    <p className="muted">
                        <When text="presence.until" at={manual.until} time />
                    </p>
                )}
                <Button icon="save" busy={by.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <FormCard
                title={t('presence.visibility_title')}
                icon="privacy"
                onSubmit={() => form.put('/settings/presence', { preserveScroll: true })}
            >
                <ListAudienceFields
                    label={t('presence.audience')}
                    name="presence"
                    audience={form.data.audience}
                    chosen={form.data.circles}
                    circles={circles}
                    onAudience={(audience) => form.setData('audience', audience)}
                    onCircles={(ids) => form.setData('circles', ids)}
                    error={form.errors.audience}
                />
                <Switch
                    label={t('presence.schedule')}
                    icon="calendar"
                    name="schedule_enabled"
                    checked={form.data.schedule_enabled}
                    onChange={(event) => form.setData('schedule_enabled', event.target.checked)}
                />
                <p className="muted">{t('presence.schedule_hint')}</p>
                {form.data.schedule_enabled && (
                    <>
                        <fieldset>
                            <legend className="label">{t('presence.days')}</legend>
                            <div className="flex flex-wrap gap-x-4">
                                {[0, 1, 2, 3, 4, 5, 6].map((day) => (
                                    <Checkbox
                                        key={day}
                                        label={t(`presence.day_${day}` as Key)}
                                        checked={(form.data.schedule_days & (1 << day)) !== 0}
                                        onChange={() =>
                                            form.setData('schedule_days', form.data.schedule_days ^ (1 << day))
                                        }
                                    />
                                ))}
                            </div>
                        </fieldset>
                        {(['schedule_from', 'schedule_to'] as const).map((field) => (
                            <Select
                                key={field}
                                label={t(`presence.${field}`)}
                                name={field}
                                icon="clock"
                                value={String(form.data[field])}
                                options={times(form.data[field])}
                                onChange={(value) => form.setData(field, Number(value))}
                                error={form.errors[field]}
                            />
                        ))}
                        <Select
                            label={t('presence.timezone')}
                            name="timezone"
                            icon="everyone"
                            value={form.data.timezone}
                            options={offered.map((zone) => ({ value: zone, label: zone, icon: 'everyone' as const }))}
                            onChange={(value) => form.setData('timezone', value)}
                            error={form.errors.timezone}
                        />
                    </>
                )}
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <section className="card-body form-stack" aria-labelledby="presence-devices">
                <h2 id="presence-devices" className="title-card label-icon">
                    <AppIcon name="devices" />
                    {t('presence.devices_title')}
                </h2>
                <p className="muted">{t('presence.devices_text')}</p>
                <ul>
                    {devices.map(({ current, device }) => (
                        <li key={device.id} className="row flex-wrap">
                            <div className="min-w-0 flex-1 basis-40">
                                <Switch
                                    label={t('presence.count_device', { browser: device.browser, os: device.os })}
                                    icon="devices"
                                    checked={!device.hidden}
                                    disabled={action.running === device.id}
                                    aria-busy={action.running === device.id || undefined}
                                    onChange={(event) =>
                                        router.put(
                                            `/settings/presence/devices/${device.id}`,
                                            { hidden: !event.target.checked },
                                            action.track(device.id, { preserveScroll: true }),
                                        )
                                    }
                                />
                                {action.running === device.id && <Spinner />}
                                <p className="muted">
                                    {current && `${t('presence.this_device')} · `}
                                    {t(device.live ? 'presence.device_live' : 'presence.device_quiet')}
                                </p>
                            </div>
                        </li>
                    ))}
                </ul>
            </section>

            <section className="card-body form-stack">
                <Form
                    title={t('presence.excluded_title')}
                    icon="hide"
                    onSubmit={() => {
                        if (!person && !handle) return;
                        router.post(
                            '/settings/presence/exclusions',
                            handle ? { handle } : { user: Number(person) },
                            action.track('exclude', {
                                preserveScroll: true,
                                onSuccess: () => {
                                    setPerson('');
                                    setHandle('');
                                },
                            }),
                        );
                    }}
                >
                    <Select
                        label={t('presence.exclude_person')}
                        name="user"
                        icon="user"
                        value={person}
                        options={candidates.map((friend) => ({
                            value: String(friend.id),
                            label: friend.name,
                            icon: 'user' as const,
                        }))}
                        onChange={setPerson}
                        disabled={candidates.length === 0}
                    />
                    <Field
                        label={t('presence.exclude_handle')}
                        name="handle"
                        icon="at"
                        value={handle}
                        onChange={(event) => setHandle(event.target.value)}
                        error={errors.handle}
                    />
                    <Button icon="hide" busy={action.running === 'exclude'} disabled={!person && !handle}>
                        {t('presence.exclude')}
                    </Button>
                </Form>
                {excluded.length === 0 ? (
                    <EmptyState
                        icon="friends"
                        title={t('presence.nobody_excluded')}
                        text={t('presence.nobody_excluded_text')}
                    />
                ) : (
                    <ul>
                        {excluded.map((other) => (
                            <PersonRow
                                key={other.id}
                                person={other}
                                actions={
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="delete"
                                        busy={action.running === `include-${other.id}`}
                                        onClick={() =>
                                            router.delete(
                                                `/settings/presence/exclusions/${other.id}`,
                                                action.track(`include-${other.id}`, { preserveScroll: true }),
                                            )
                                        }
                                    >
                                        {t('presence.include')}
                                    </Button>
                                }
                            />
                        ))}
                    </ul>
                )}
            </section>
        </>
    );
}

PresenceSettings.layout = inSettings((_, t) => t('nav.presence'));
