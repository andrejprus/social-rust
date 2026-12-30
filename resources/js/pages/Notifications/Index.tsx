import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { DatePicker } from '../../components/DatePicker';
import { Dialog, ConfirmDialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form } from '../../components/Form';
import { GrowingList } from '../../components/GrowingList';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { NoiseOffer } from '../../components/notifications/NoiseOffer';
import { NotificationCard, type Acts } from '../../components/notifications/NotificationCard';
import type { NotificationRow } from '../../components/notifications/types';
import { Button, EmptyState, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { inApp } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { addDays, today } from '../../lib/date';
import { announceInbox, useInboxSignal } from '../../lib/inbox';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { BACKGROUND } from '../../lib/poll';
import { closeShown } from '../../lib/push';

interface Lists {
    items?: { data: NotificationRow[] };
    pinned: NotificationRow[];
}

/** The newest first, as the server sends them. */
const ordered = (rows: NotificationRow[]) =>
    [...rows].sort((a, b) => b.occurredAt.localeCompare(a.occurredAt) || b.id - a.id);

/** The same change made to a row wherever it stands; `null` takes it out. */
function changed(lists: Lists, id: number, change: (row: NotificationRow) => NotificationRow | null): Lists {
    const apply = (rows: NotificationRow[]) =>
        rows.flatMap((row) => (row.id === id ? [change(row)].filter((kept) => kept !== null) : [row]));

    return { pinned: apply(lists.pinned), items: lists.items && { ...lists.items, data: apply(lists.items.data) } };
}

function Days({ rows, acts }: { rows: NotificationRow[]; acts: Acts }) {
    const t = useT();
    const days = [...new Set(rows.map((row) => row.day))];

    return (
        <div className="form-stack">
            {days.map((day) => {
                const held = rows.filter((row) => row.day === day);
                const name = held[0].dayName;

                return (
                    <section key={day} className="form-stack" aria-labelledby={`day-${day}`}>
                        <h2 id={`day-${day}`} className="title-card">
                            {name ? t(`notification.${name}`) : <When text="notification.day" at={day} day />}
                        </h2>
                        <ul className="form-stack">
                            {held.map((row) => (
                                <NotificationCard key={row.id} row={row} acts={acts} />
                            ))}
                        </ul>
                    </section>
                );
            })}
        </div>
    );
}

export default function Notifications({
    asOf,
    pinned,
    items,
    filters,
    topics,
    noisy,
}: {
    asOf: string;
    pinned: NotificationRow[];
    items?: { data: NotificationRow[] };
    filters: { status: string; topic: string; source: string; priority: string; group: string };
    topics: string[];
    noisy: string | null;
}) {
    const t = useT();
    const action = useAction<'list' | 'all' | 'snooze' | 'delete'>();
    const refreshing = useLatched(action.running === 'list');
    const errors = usePage().props.errors;
    const [why, setWhy] = useState<NotificationRow | null>(null);
    const [later, setLater] = useState<NotificationRow | null>(null);
    const [doomed, setDoomed] = useState<NotificationRow | null>(null);
    const [day, setDay] = useState('');

    // Only what a change can move: the list itself keeps what the reader loaded.
    const quiet = { only: ['notifications', 'status'], preserveScroll: true, preserveState: true };
    const shown = (change: (lists: Lists) => Lists) =>
        router.optimistic<Lists>((props) => change({ items: props.items, pinned: props.pinned }));
    const acts: Acts = {
        read: (row, read) => {
            const visit = shown((lists) =>
                changed(lists, row.id, (held) => ({ ...held, unread: !read, fresh: false })),
            );
            const options = {
                ...quiet,
                onSuccess: () => {
                    announceInbox();
                    if (read) closeShown([row.id]);
                },
            };
            if (read) visit.put(`/notifications/${row.id}/read`, {}, options);
            else visit.delete(`/notifications/${row.id}/read`, options);
        },
        pin: (row, pin) => {
            const visit = shown((lists) => {
                const without = changed(lists, row.id, () => null);
                const moved = { ...row, pinned: pin };

                return pin
                    ? { ...without, pinned: [moved, ...without.pinned] }
                    : {
                          ...without,
                          items: without.items && { ...without.items, data: ordered([moved, ...without.items.data]) },
                      };
            });
            if (pin) visit.put(`/notifications/${row.id}/pin`, {}, quiet);
            else visit.delete(`/notifications/${row.id}/pin`, quiet);
        },
        remove: setDoomed,
        snooze: (row, minutes) =>
            shown((lists) => changed(lists, row.id, () => null)).put(
                `/notifications/${row.id}/snooze`,
                { minutes },
                { ...quiet, onSuccess: announceInbox },
            ),
        snoozeUntil: (row) => {
            setDay(addDays(today(), 1));
            setLater(row);
        },
        unsnooze: (row) =>
            shown((lists) =>
                changed(lists, row.id, (held) =>
                    filters.status === 'snoozed' ? null : { ...held, snoozedUntil: null },
                ),
            ).delete(`/notifications/${row.id}/snooze`, { ...quiet, onSuccess: announceInbox }),
        why: setWhy,
        mute: (row) =>
            router.post(
                '/settings/notifications/rules',
                { scope: 'author', target: String(row.actor!.id), effect: 'mute' },
                quiet,
            ),
    };

    // Whatever has been on screen loses its dot the next time.
    const fresh = [...pinned, ...(items?.data ?? [])].filter((row) => row.fresh).map((row) => row.id);
    const looked = fresh.join(',');
    useEffect(() => {
        if (!looked) return;
        router.post(
            '/notifications/seen',
            { ids: looked.split(',').map(Number) },
            { only: ['notifications'], preserveScroll: true, preserveState: true, async: true, headers: BACKGROUND },
        );
    }, [looked]);
    // Read or removed in another tab.
    useInboxSignal(() => router.reload({ only: ['pinned', 'items', 'asOf'], reset: ['items'], headers: BACKGROUND }));

    const any = { value: '', label: t('notification.filter_any'), icon: 'list-check' as const };
    const fields: FilterField[] = [
        {
            name: 'status',
            label: t('notification.filter_status'),
            icon: 'mail',
            options: [
                any,
                { value: 'new', label: t('notification.filter_new'), icon: 'mail' },
                { value: 'snoozed', label: t('notification.filter_snoozed'), icon: 'clock' },
            ],
        },
        {
            name: 'topic',
            label: t('notification.filter_topic'),
            icon: 'list',
            options: [
                any,
                ...topics.map((topic) => ({
                    value: topic,
                    label: t(`notification.topic_${topic}` as Key),
                    icon: 'notifications' as const,
                })),
            ],
        },
        {
            name: 'source',
            label: t('notification.filter_source'),
            icon: 'link',
            options: [
                any,
                { value: 'posts', label: t('notification.source_posts'), icon: 'posts' },
                { value: 'people', label: t('notification.source_people'), icon: 'user' },
                { value: 'requests', label: t('notification.source_requests'), icon: 'user-plus' },
                { value: 'account', label: t('notification.source_account'), icon: 'shield' },
            ],
        },
        {
            name: 'priority',
            label: t('notification.filter_priority'),
            icon: 'star',
            options: [any, { value: 'high', label: t('notification.filter_high'), icon: 'star' }],
        },
    ];
    const visit = (values: FilterValues) =>
        router.get(
            '/notifications',
            { ...(filters.group ? { group: filters.group } : {}), ...filled(values) },
            action.track('list', { preserveScroll: true, preserveState: true }),
        );
    const narrowed = Boolean(filters.status || filters.topic || filters.source || filters.priority);

    return (
        <>
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h1 className="title-page">{t('notification.title')}</h1>
                <Button
                    type="button"
                    variant="secondary"
                    icon="check"
                    busy={action.running === 'all'}
                    onClick={() =>
                        router.post(
                            '/notifications/read-all',
                            { until: asOf },
                            action.track('all', {
                                preserveScroll: true,
                                onSuccess: () => {
                                    announceInbox();
                                    closeShown('all');
                                },
                            }),
                        )
                    }
                >
                    {t('notification.mark_all')}
                </Button>
            </div>
            <Link href="/settings/notifications" className="link">
                <AppIcon name="bell-cog" />
                {t('notification.settings')}
            </Link>
            <ErrorText>{errors.target}</ErrorText>
            <NoiseOffer topic={noisy} />
            {filters.group && (
                <Link href="/notifications" className="link">
                    <AppIcon name="back" />
                    {t('notification.all')}
                </Link>
            )}
            <FilterPanel
                fields={fields}
                value={filters}
                busy={action.running === 'list'}
                status={(values) => <LiveCount url={`/notifications/count?group=${filters.group}`} values={values} />}
                onApply={visit}
            />
            <ErrorText>{errors.decision ?? errors.until}</ErrorText>
            {refreshing ? (
                <Skeleton shape="list" />
            ) : (
                <>
                    {pinned.length > 0 && (
                        <section className="form-stack" aria-labelledby="pinned">
                            <h2 id="pinned" className="title-card label-icon">
                                <AppIcon name="pin" />
                                {t('notification.pinned')}
                            </h2>
                            <ul className="form-stack">
                                {pinned.map((row) => (
                                    <NotificationCard key={row.id} row={row} acts={acts} />
                                ))}
                            </ul>
                        </section>
                    )}
                    <GrowingList
                        name="items"
                        items={items?.data}
                        empty={
                            pinned.length > 0 ? null : (
                                <EmptyState
                                    icon="notifications"
                                    title={t(narrowed ? 'filter.none' : 'notification.empty')}
                                    text={t('notification.empty_text')}
                                />
                            )
                        }
                    >
                        {(rows) => <Days rows={rows} acts={acts} />}
                    </GrowingList>
                </>
            )}
            <Dialog open={why !== null} title={t('notification.why')} icon="about" onClose={() => setWhy(null)}>
                {why && <p>{t(`notification.reason_${why.reason}` as Key)}</p>}
            </Dialog>
            <Dialog
                open={later !== null}
                title={t('notification.snooze_date')}
                icon="calendar"
                onClose={() => setLater(null)}
            >
                {later && (
                    <Form
                        title={t('notification.snooze_form')}
                        level={3}
                        onSubmit={() =>
                            router.put(
                                `/notifications/${later.id}/snooze`,
                                { until: day },
                                action.track('snooze', {
                                    preserveScroll: true,
                                    preserveState: true,
                                    onSuccess: () => {
                                        setLater(null);
                                        announceInbox();
                                    },
                                }),
                            )
                        }
                    >
                        <DatePicker
                            name="until"
                            label={t('notification.snooze_until')}
                            icon="calendar"
                            value={day}
                            onChange={setDay}
                            min={addDays(today(), 1)}
                            max={addDays(today(), 365)}
                            error={errors.until}
                        />
                        <div className="flex justify-end">
                            <Button icon="check" busy={action.running === 'snooze'}>
                                {t('notification.snooze_save')}
                            </Button>
                        </div>
                    </Form>
                )}
            </Dialog>
            <ConfirmDialog
                open={doomed !== null}
                title={t('notification.delete')}
                text={t('notification.delete_text')}
                confirmLabel={t('notification.delete')}
                icon="delete"
                onClose={() => setDoomed(null)}
                onConfirm={() => {
                    const row = doomed!;
                    setDoomed(null);
                    shown((lists) => changed(lists, row.id, () => null)).delete(`/notifications/${row.id}`, {
                        ...quiet,
                        onSuccess: announceInbox,
                    });
                }}
            />
        </>
    );
}

Notifications.layout = inApp((_, t) => ({ title: t('nav.notifications') }));
