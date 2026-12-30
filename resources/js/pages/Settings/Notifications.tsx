import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Switch } from '../../components/Choice';
import { DatePicker } from '../../components/DatePicker';
import { DeferredBlock } from '../../components/DeferredBlock';
import { ConfirmDialog } from '../../components/Dialog';
import { Form, FormCard } from '../../components/Form';
import { NoiseOffer } from '../../components/notifications/NoiseOffer';
import { PushPanel, type Push } from '../../components/PushPanel';
import { Select, type Option } from '../../components/Select';
import { Button, ErrorText, Field, Status } from '../../components/ui';
import { When } from '../../components/When';
import { inSettings } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { addDays, today } from '../../lib/date';
import { useT, type Key } from '../../lib/i18n';
import type { PersonSummary } from '../../types';

type Channel = 'inApp' | 'email' | 'pushDesktop' | 'pushMobile';

interface TopicRow {
    topic: string;
    mandatory: boolean;
    inApp: boolean;
    email: boolean;
    pushDesktop: boolean;
    pushMobile: boolean;
}

interface Settings {
    preset: string;
    replyScope: string;
    priorityCircle: string;
    hourlyLimit: number;
    timezone: string;
    quietEnabled: boolean;
    quietStart: number;
    quietEnd: number;
    weekendQuietStart: number;
    weekendQuietEnd: number;
    workEnabled: boolean;
    workStart: number;
    workEnd: number;
    workQuietStart: number;
    workQuietEnd: number;
    closeBypassesQuiet: boolean;
    activeOnly: boolean;
    vacationUntil: string | null;
}

interface Rule {
    id: number;
    scope: 'author' | 'keyword';
    label: string | null;
    effect: 'mute' | 'notify' | 'priority';
}

interface Contact {
    id: number;
    person: PersonSummary | null;
}

const CHANNELS: { key: Channel; label: Key; icon: IconName }[] = [
    { key: 'inApp', label: 'notification.channel_in_app', icon: 'notifications' },
    { key: 'email', label: 'notification.channel_email', icon: 'mail' },
    { key: 'pushDesktop', label: 'notification.channel_push_desktop', icon: 'devices' },
    { key: 'pushMobile', label: 'notification.channel_push_mobile', icon: 'devices' },
];

const PRESETS: { preset: string; label: Key; icon: IconName }[] = [
    { preset: 'inside', label: 'notification.preset_inside', icon: 'notifications' },
    { preset: 'replies_mentions', label: 'notification.preset_replies_mentions', icon: 'reply' },
    { preset: 'default', label: 'notification.preset_default', icon: 'undo' },
];

const quiet = { preserveScroll: true, preserveState: true };

/** Every half hour of a day, as minutes after midnight. */
function times(held: number): Option[] {
    const minutes = [...new Set([...Array.from({ length: 48 }, (_, at) => at * 30), held])].sort((a, b) => a - b);
    const two = (value: number) => String(value).padStart(2, '0');

    return minutes.map((minute) => ({
        value: String(minute),
        label: `${two(Math.floor(minute / 60))}:${two(minute % 60)}`,
        icon: 'clock' as const,
    }));
}

function Matrix({ rows }: { rows: TopicRow[] }) {
    const t = useT();
    const errors = usePage().props.errors;
    const set = (row: TopicRow, channel: Channel, on: boolean) => {
        const next = { ...row, [channel]: on };
        router
            .optimistic<{ matrix: TopicRow[] }>((props) => ({
                matrix: props.matrix.map((held) => (held.topic === row.topic ? next : held)),
            }))
            .put(
                '/settings/notifications/matrix',
                {
                    topic: next.topic,
                    in_app: next.inApp,
                    email: next.email,
                    push_desktop: next.pushDesktop,
                    push_mobile: next.pushMobile,
                },
                { ...quiet, only: ['matrix', 'status'] },
            );
    };

    return (
        <div className="form-stack">
            <ErrorText>{errors.topic}</ErrorText>
            {rows.map((row) => (
                <fieldset key={row.topic} className="channel-row">
                    <legend className="label">{t(`notification.topic_${row.topic}` as Key)}</legend>
                    {row.mandatory ? (
                        <p className="muted pending">
                            <AppIcon name="lock" />
                            {t('notification.mandatory')}
                        </p>
                    ) : (
                        <div className="channel-switches">
                            {CHANNELS.map((channel) => (
                                <Switch
                                    key={channel.key}
                                    label={t(channel.label)}
                                    icon={channel.icon}
                                    checked={row[channel.key]}
                                    onChange={(event) => set(row, channel.key, event.target.checked)}
                                />
                            ))}
                        </div>
                    )}
                </fieldset>
            ))}
        </div>
    );
}

type Minutes =
    | 'quiet_start'
    | 'quiet_end'
    | 'weekend_quiet_start'
    | 'weekend_quiet_end'
    | 'work_start'
    | 'work_end'
    | 'work_quiet_start'
    | 'work_quiet_end';

function Timing({ settings }: { settings: Settings }) {
    const t = useT();
    // Sent under the names the server reads.
    const form = useForm({
        timezone: settings.timezone,
        reply_scope: settings.replyScope,
        priority_circle: settings.priorityCircle,
        hourly_limit: settings.hourlyLimit,
        quiet_enabled: settings.quietEnabled,
        quiet_start: settings.quietStart,
        quiet_end: settings.quietEnd,
        weekend_quiet_start: settings.weekendQuietStart,
        weekend_quiet_end: settings.weekendQuietEnd,
        work_enabled: settings.workEnabled,
        work_start: settings.workStart,
        work_end: settings.workEnd,
        work_quiet_start: settings.workQuietStart,
        work_quiet_end: settings.workQuietEnd,
        close_bypasses_quiet: settings.closeBypassesQuiet,
        active_only: settings.activeOnly,
        vacation_until: settings.vacationUntil,
    });
    const data = form.data;
    // The server has a zone of its own, so the device's is read once the page is on it.
    const [zone, setZone] = useState('');
    useEffect(() => setZone(Intl.DateTimeFormat().resolvedOptions().timeZone), []);
    const time = (name: Minutes, label: Key) => (
        <Select
            name={name}
            label={t(label)}
            icon="clock"
            options={times(data[name])}
            value={String(data[name])}
            onChange={(value) => form.setData(name, Number(value))}
            error={form.errors[name]}
        />
    );
    const choice = (name: 'reply_scope' | 'priority_circle', label: Key, icon: IconName, values: string[]) => (
        <Select
            name={name}
            label={t(label)}
            icon={icon}
            options={values.map((value) => ({
                value,
                label: t(`notification.${name === 'reply_scope' ? 'scope' : 'circle'}_${value}` as Key),
                icon,
            }))}
            value={data[name]}
            onChange={(value) => form.setData(name, value)}
            error={form.errors[name]}
        />
    );
    const flag = (name: 'quiet_enabled' | 'work_enabled' | 'close_bypasses_quiet' | 'active_only', label: Key) => (
        <Switch label={t(label)} checked={data[name]} onChange={(event) => form.setData(name, event.target.checked)} />
    );

    return (
        <FormCard title={t('notification.timing_title')} onSubmit={() => form.put('/settings/notifications', quiet)}>
            <p className="muted">{t('notification.timing_hint')}</p>
            {choice('reply_scope', 'notification.reply_scope', 'reply', ['direct', 'thread'])}
            {choice('priority_circle', 'notification.priority_circle', 'star', ['none', 'close', 'work'])}
            <Select
                name="hourly_limit"
                label={t('notification.hourly_limit')}
                icon="clock"
                options={[...new Set([1, 3, 5, 10, 20, 50, data.hourly_limit])]
                    .sort((a, b) => a - b)
                    .map((value) => ({ value: String(value), label: String(value), icon: 'clock' as const }))}
                value={String(data.hourly_limit)}
                onChange={(value) => form.setData('hourly_limit', Number(value))}
                error={form.errors.hourly_limit}
            />
            <p className="muted">{t('notification.zone', { zone: data.timezone })}</p>
            <ErrorText>{form.errors.timezone}</ErrorText>
            {zone && zone !== data.timezone && (
                <Button type="button" variant="secondary" icon="clock" onClick={() => form.setData('timezone', zone)}>
                    {t('notification.use_zone', { zone })}
                </Button>
            )}
            {flag('quiet_enabled', 'notification.quiet_enabled')}
            {data.quiet_enabled && (
                <div className="time-pairs">
                    {time('quiet_start', 'notification.quiet_start')}
                    {time('quiet_end', 'notification.quiet_end')}
                    {time('weekend_quiet_start', 'notification.weekend_start')}
                    {time('weekend_quiet_end', 'notification.weekend_end')}
                    {time('work_quiet_start', 'notification.work_quiet_start')}
                    {time('work_quiet_end', 'notification.work_quiet_end')}
                </div>
            )}
            {flag('work_enabled', 'notification.work_enabled')}
            {data.work_enabled ? (
                <div className="time-pairs">
                    {time('work_start', 'notification.work_start')}
                    {time('work_end', 'notification.work_end')}
                </div>
            ) : (
                <Button
                    type="button"
                    variant="secondary"
                    icon="briefcase"
                    onClick={() =>
                        form.setData((held) => ({ ...held, work_enabled: true, work_start: 540, work_end: 1020 }))
                    }
                >
                    {t('notification.quiet_at_work')}
                </Button>
            )}
            {flag('close_bypasses_quiet', 'notification.close_bypass')}
            {flag('active_only', 'notification.active_only')}
            <DatePicker
                name="vacation_until"
                label={t('notification.vacation')}
                icon="calendar"
                value={data.vacation_until ?? ''}
                onChange={(value) => form.setData('vacation_until', value || null)}
                min={data.vacation_until && data.vacation_until < today() ? data.vacation_until : today()}
                max={addDays(today(), 366)}
                error={form.errors.vacation_until}
            />
            <Button icon="save" busy={form.processing}>
                {t('notification.save')}
            </Button>
        </FormCard>
    );
}

/** The choice of a person, which waits for the list of friends. */
function PersonSelect(props: {
    name: string;
    choices?: PersonSummary[];
    value: string;
    onChange: (value: string) => void;
    error?: string;
}) {
    const t = useT();
    const { choices, ...select } = props;

    return (
        <DeferredBlock name="choices">
            {() =>
                choices?.length ? (
                    <Select
                        {...select}
                        label={t('notification.rule_person')}
                        icon="user"
                        options={choices.map((person) => ({
                            value: String(person.id),
                            label: person.name,
                            icon: 'user' as const,
                        }))}
                    />
                ) : (
                    <p className="muted">{t('notification.nobody')}</p>
                )
            }
        </DeferredBlock>
    );
}

function Rules({ rules, choices }: { rules: Rule[]; choices?: PersonSummary[] }) {
    const t = useT();
    const action = useAction<number>();
    const form = useForm({ scope: 'keyword', target: '', effect: 'notify' });
    const byAuthor = form.data.scope === 'author';

    return (
        <section className="card-body form-stack" aria-labelledby="rules">
            <h2 id="rules" className="title-card">
                {t('notification.rules_title')}
            </h2>
            {rules.length === 0 ? (
                <p className="muted">{t('notification.rules_empty')}</p>
            ) : (
                <ul className="rows">
                    {rules.map((rule) => {
                        const name = rule.label ?? t('notification.someone');

                        return (
                            <li key={rule.id} className="flex items-center justify-between gap-2">
                                <span className="label-icon min-w-0">
                                    <AppIcon name={rule.scope === 'author' ? 'user' : 'search'} />
                                    <span className="break-words">
                                        {t(`notification.effect_${rule.effect}` as Key)}: {name}
                                    </span>
                                </span>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="delete"
                                    busy={action.running === rule.id}
                                    aria-label={t('notification.rule_remove', { name })}
                                    onClick={() =>
                                        router.delete(
                                            `/settings/notifications/rules/${rule.id}`,
                                            action.track(rule.id, quiet),
                                        )
                                    }
                                >
                                    {t('notification.remove')}
                                </Button>
                            </li>
                        );
                    })}
                </ul>
            )}
            <Form
                title={t('notification.rule_add')}
                level={3}
                onSubmit={() =>
                    form.post('/settings/notifications/rules', { ...quiet, onSuccess: () => form.reset('target') })
                }
            >
                <Select
                    name="scope"
                    label={t('notification.rule_scope')}
                    icon="filter"
                    options={[
                        { value: 'keyword', label: t('notification.scope_keyword'), icon: 'search' },
                        { value: 'author', label: t('notification.scope_author'), icon: 'user' },
                    ]}
                    value={form.data.scope}
                    onChange={(scope) => form.setData((held) => ({ ...held, scope, target: '' }))}
                />
                {byAuthor ? (
                    <PersonSelect
                        name="target"
                        choices={choices}
                        value={form.data.target}
                        onChange={(target) => form.setData('target', target)}
                        error={form.errors.target}
                    />
                ) : (
                    <Field
                        icon="search"
                        name="target"
                        label={t('notification.rule_word')}
                        maxLength={40}
                        value={form.data.target}
                        onChange={(event) => form.setData('target', event.target.value)}
                        error={form.errors.target}
                    />
                )}
                <Select
                    name="effect"
                    label={t('notification.rule_effect')}
                    icon="notifications"
                    options={[
                        { value: 'notify', label: t('notification.effect_notify'), icon: 'notifications' },
                        { value: 'priority', label: t('notification.effect_priority'), icon: 'star' },
                        { value: 'mute', label: t('notification.effect_mute'), icon: 'mute' },
                    ]}
                    value={form.data.effect}
                    onChange={(effect) => form.setData('effect', effect)}
                />
                <Button icon="create" busy={form.processing}>
                    {t('notification.rule_save')}
                </Button>
            </Form>
        </section>
    );
}

function Work({ contacts, choices }: { contacts: Contact[]; choices?: PersonSummary[] }) {
    const t = useT();
    const action = useAction<number>();
    const form = useForm({ contact: '' });

    return (
        <section className="card-body form-stack" aria-labelledby="work">
            <h2 id="work" className="title-card">
                {t('notification.contacts_title')}
            </h2>
            <p className="muted">{t('notification.contacts_hint')}</p>
            {contacts.length > 0 && (
                <ul className="rows">
                    {contacts.map((contact) => {
                        const name = contact.person?.name ?? t('notification.someone');

                        return (
                            <li key={contact.id} className="flex items-center justify-between gap-2">
                                <span className="label-icon min-w-0">
                                    <AppIcon name="briefcase" />
                                    <span className="break-words">{name}</span>
                                </span>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="delete"
                                    busy={action.running === contact.id}
                                    aria-label={t('notification.contact_remove', { name })}
                                    onClick={() =>
                                        router.delete(
                                            `/settings/notifications/contacts/${contact.id}`,
                                            action.track(contact.id, quiet),
                                        )
                                    }
                                >
                                    {t('notification.remove')}
                                </Button>
                            </li>
                        );
                    })}
                </ul>
            )}
            <Form
                title={t('notification.contact_add')}
                level={3}
                onSubmit={() =>
                    form.post('/settings/notifications/contacts', { ...quiet, onSuccess: () => form.reset() })
                }
            >
                <PersonSelect
                    name="contact"
                    choices={choices}
                    value={form.data.contact}
                    onChange={(contact) => form.setData('contact', contact)}
                    error={form.errors.contact}
                />
                <Button icon="create" busy={form.processing}>
                    {t('notification.contact_save')}
                </Button>
            </Form>
        </section>
    );
}

export default function NotificationSettings({
    matrix,
    heldUntil,
    settings,
    rules,
    contacts,
    choices,
    noisy,
    outbound,
    push,
}: {
    matrix: TopicRow[];
    heldUntil: string | null;
    settings: Settings;
    rules: Rule[];
    contacts: Contact[];
    choices?: PersonSummary[];
    noisy: string | null;
    outbound: { email: boolean; push: boolean };
    push: Push;
}) {
    const t = useT();
    const action = useAction<string>();
    const [restoring, setRestoring] = useState(false);
    const apply = (preset: string) =>
        router.post(
            '/settings/notifications/preset',
            { preset },
            // The form below starts again from what the preset stored.
            action.track(preset, { preserveScroll: true, onSuccess: () => setRestoring(false) }),
        );
    const notSent =
        outbound.email && outbound.push
            ? null
            : outbound.email
              ? 'notification.outbound_no_push'
              : outbound.push
                ? 'notification.outbound_no_email'
                : 'notification.outbound_off';

    return (
        <>
            <Status />
            <NoiseOffer topic={noisy} />
            <section className="card-body form-stack" aria-labelledby="channels">
                <h2 id="channels" className="title-card">
                    {t('notification.channels_title')}
                </h2>
                {notSent && <p className="muted">{t(notSent)}</p>}
                <div className="flex flex-wrap gap-2">
                    {PRESETS.map((entry) => (
                        <Button
                            key={entry.preset}
                            type="button"
                            variant="secondary"
                            icon={entry.icon}
                            busy={action.running === entry.preset}
                            onClick={() => (entry.preset === 'default' ? setRestoring(true) : apply(entry.preset))}
                        >
                            {t(entry.label)}
                        </Button>
                    ))}
                </div>
                <Matrix rows={matrix} />
                <p role="status" className="muted">
                    {heldUntil ? (
                        <When text="notification.held_until" at={heldUntil} time />
                    ) : (
                        t('notification.held_nothing')
                    )}
                </p>
            </section>
            <PushPanel push={push} />
            <Timing key={JSON.stringify(settings)} settings={settings} />
            <Rules rules={rules} choices={choices} />
            <Work contacts={contacts} choices={choices} />
            <ConfirmDialog
                open={restoring}
                title={t('notification.preset_default')}
                text={t('notification.restore_text')}
                confirmLabel={t('notification.preset_default')}
                icon="undo"
                variant="primary"
                busy={action.running === 'default'}
                onClose={() => setRestoring(false)}
                onConfirm={() => apply('default')}
            />
        </>
    );
}

NotificationSettings.layout = inSettings((_, t) => t('settings.notifications'));
