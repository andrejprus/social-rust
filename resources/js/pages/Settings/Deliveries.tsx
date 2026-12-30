import { router, usePage } from '@inertiajs/react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { GrowingList } from '../../components/GrowingList';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import { inSettings } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';

interface Sending {
    id: number;
    event: number;
    topic: string | null;
    channel: 'mail' | 'push';
    state: string;
    errorKind: string | null;
    attempts: number;
    createdAt: string;
    queuedAt: string | null;
    sentAt: string | null;
    confirmedAt: string | null;
    waitsUntil: string | null;
    queuedAfter: number | null;
    sentAfter: number | null;
    confirmedAfter: number | null;
}

const CHANNEL_ICONS: Record<Sending['channel'], IconName> = { mail: 'mail', push: 'bell-ringing' };

const STATE_ICONS: Record<string, IconName> = {
    pending: 'clock',
    deferred: 'clock',
    failed: 'refresh',
    sending: 'mail-fast',
    sent: 'check',
    delivered: 'check',
    merged: 'list',
    cancelled: 'clear',
    dead: 'error',
};

function Row({ row }: { row: Sending }) {
    const t = useT();
    const stages: [Key, number | null][] = [
        ['notification.stage_queued', row.queuedAfter],
        ['notification.stage_sent', row.sentAfter],
        ['notification.stage_confirmed', row.confirmedAfter],
    ];

    return (
        <li className="card-body form-stack">
            <h2 className="title-card label-icon">
                <AppIcon name={CHANNEL_ICONS[row.channel]} />
                <span className="min-w-0 break-words">
                    {row.topic ? t(`notification.topic_${row.topic}` as Key) : t('notification.event_gone')}
                </span>
            </h2>
            <p className="label-icon">
                <AppIcon name={STATE_ICONS[row.state] ?? 'clock'} />
                {`${t(`notification.sending_${row.channel}`)}: ${t(`notification.state_${row.state}` as Key)}`}
            </p>
            {row.errorKind && (
                <p className="label-icon">
                    <AppIcon name="error" />
                    {t(`notification.error_${row.errorKind}` as Key)}
                </p>
            )}
            <ul className="muted">
                <li>
                    <When text="notification.stage_created" at={row.createdAt} time />
                </li>
                {stages.map(([key, seconds]) => (seconds === null ? null : <li key={key}>{t(key, { seconds })}</li>))}
                {row.waitsUntil && (
                    <li>
                        <When text="notification.stage_waits" at={row.waitsUntil} time />
                    </li>
                )}
                {row.attempts > 1 && <li>{t('notification.attempts', { count: row.attempts })}</li>}
            </ul>
        </li>
    );
}

export default function Deliveries({
    items,
    filters,
    states,
    errorKinds,
}: {
    items?: { data: Sending[] };
    filters: { channel: string; state: string; error: string };
    states: string[];
    errorKinds: string[];
}) {
    const t = useT();
    const action = useAction<'list'>();
    const refreshing = useLatched(action.running === 'list');
    const rescued = usePage().rescuedProps;
    const any = { value: '', label: t('notification.filter_any'), icon: 'list-check' as const };
    const fields: FilterField[] = [
        {
            name: 'channel',
            label: t('notification.filter_channel'),
            icon: 'mail-fast',
            options: [
                any,
                { value: 'mail', label: t('notification.sending_mail'), icon: 'mail' },
                { value: 'push', label: t('notification.sending_push'), icon: 'bell-ringing' },
            ],
        },
        {
            name: 'state',
            label: t('notification.filter_state'),
            icon: 'list',
            options: [
                any,
                ...states.map((state) => ({
                    value: state,
                    label: t(`notification.state_${state}` as Key),
                    icon: STATE_ICONS[state] ?? 'clock',
                })),
            ],
        },
        {
            name: 'error',
            label: t('notification.filter_error'),
            icon: 'error',
            options: [
                any,
                ...errorKinds.map((kind) => ({
                    value: kind,
                    label: t(`notification.error_${kind}` as Key),
                    icon: 'error' as const,
                })),
            ],
        },
    ];
    const visit = (values: FilterValues) =>
        router.get(
            '/settings/notifications/deliveries',
            filled(values),
            action.track('list', { preserveScroll: true, preserveState: true }),
        );
    const narrowed = Boolean(filters.channel || filters.state || filters.error);

    return (
        <>
            <p className="muted">{t('notification.deliveries_hint')}</p>
            <FilterPanel
                fields={fields}
                value={filters}
                busy={action.running === 'list'}
                status={(values) => <LiveCount url="/settings/notifications/deliveries/count" values={values} />}
                onApply={visit}
            />
            {refreshing ? (
                <Skeleton shape="list" />
            ) : (
                <GrowingList
                    name="items"
                    items={rescued?.includes('items') ? undefined : items?.data}
                    empty={
                        <EmptyState
                            icon="mail-fast"
                            title={t(narrowed ? 'filter.none' : 'notification.deliveries_empty')}
                            text={t('notification.deliveries_empty_text')}
                        />
                    }
                >
                    {(rows) => (
                        <ul className="form-stack">
                            {rows.map((row) => (
                                <Row key={row.id} row={row} />
                            ))}
                        </ul>
                    )}
                </GrowingList>
            )}
        </>
    );
}

Deliveries.layout = inSettings((_, t) => t('settings.deliveries'));
