import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useId, useState, useSyncExternalStore } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox, Switch } from '../../components/Choice';
import { DatePicker } from '../../components/DatePicker';
import { Dialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { GrowingList } from '../../components/GrowingList';
import { Skeleton } from '../../components/Loading';
import { Avatar, Button, EmptyState, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { addDays } from '../../lib/date';
import { formerFollows, keepFormerFollows, type FormerFollow } from '../../lib/formerFollows';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

export interface FollowRow {
    id: number;
    userId: number;
    person: PersonSummary | null;
    status: 'pending' | 'active' | 'declined';
    paused: boolean;
    pausedUntil: string | null;
    since: string | null;
    mutual: boolean;
    hideReposts: boolean;
    originalsOnly: boolean;
    topics: string[];
    offered: string[];
}

interface Chosen {
    kind: string;
    status: string;
    from: string;
    to: string;
}

/** What a change on this screen can alter; the rest of the page stays as it is. */
const CHANGED = ['follows', 'total', 'status', 'navigation'];
/** The list is read from its start again: the stretches it has grown by would keep what is gone. */
const AFRESH = { only: CHANGED, reset: ['follows'] };
/** The most the server takes at once. */
const MAX_BATCH = 500;

export default function Following({
    follows,
    total,
    filters,
    tomorrow,
}: {
    /** Absent where reading it failed. */
    follows?: { data: FollowRow[] };
    total: number;
    filters: Chosen;
    tomorrow: string;
}) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const [selected, setSelected] = useState<number[]>([]);
    const [keep, setKeep] = useState(false);
    const [editing, setEditing] = useState<FollowRow | null>(null);
    const former = useFormer();
    const incoming = filters.kind === 'followers' || filters.kind === 'requests';
    const loaded = follows?.data ?? [];
    const chosen = selected.filter((author) => loaded.some((row) => row.userId === author)).slice(0, MAX_BATCH);
    const filtered = Object.values({ ...filters, zone: '' }).some(Boolean);

    const fields: FilterField[] = [
        {
            name: 'kind',
            label: t('follow.filter_kind'),
            icon: 'rss',
            options: [
                { value: '', label: t('follow.kind_following'), icon: 'rss' },
                { value: 'followers', label: t('follow.kind_followers'), icon: 'friends' },
                { value: 'mutual', label: t('follow.kind_mutual'), icon: 'compare' },
                { value: 'requests', label: t('follow.kind_requests'), icon: 'user-plus' },
            ],
        },
        {
            name: 'status',
            label: t('follow.filter_status'),
            icon: 'list-check',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                { value: 'active', label: t('follow.status_active'), icon: 'check' },
                ...(incoming ? [] : [{ value: 'paused', label: t('follow.status_paused'), icon: 'pause' as const }]),
                { value: 'pending', label: t('follow.status_pending'), icon: 'reminders' },
            ],
        },
        { name: 'from', label: t('follow.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('follow.filter_to'), icon: 'calendar', date: true },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/following',
            filled(values),
            action.track('list', {
                only: ['follows', 'filters', 'total', 'status'],
                reset: ['follows'],
                preserveScroll: true,
                preserveState: true,
            }),
        );
    const visit = (name: string) => action.track(name, { ...AFRESH, preserveScroll: true, preserveState: true });
    const unfollow = () => {
        if (keep) {
            const gone = loaded.flatMap((row) =>
                chosen.includes(row.userId) && row.person
                    ? [{ id: row.userId, name: row.person.name, handle: row.person.handle }]
                    : [],
            );
            former.keep([...gone, ...former.list.filter((kept) => !gone.some((one) => one.id === kept.id))]);
        }
        router.delete(
            '/following',
            action.track('batch', {
                data: { authors: chosen },
                ...AFRESH,
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setSelected([]),
            }),
        );
    };

    return (
        <>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="rss" />
                    {t(`follow.kind_${filters.kind || 'following'}` as Key)}
                </h2>
                <FilterPanel
                    fields={fields}
                    value={{ ...filters }}
                    busy={action.running === 'list'}
                    status={(values) => <LiveCount url="/following/count" values={values} total={total} />}
                    onApply={apply}
                />
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : (
                    <GrowingList
                        name="follows"
                        items={follows?.data}
                        empty={
                            filtered ? (
                                <p className="muted">{t('filter.none')}</p>
                            ) : (
                                <EmptyState icon="rss" title={t('follow.empty_title')} text={t('follow.empty_text')} />
                            )
                        }
                    >
                        {(rows) => (
                            <ul className="rows">
                                {rows.map((row) => (
                                    <li key={row.id} className="row flex-wrap">
                                        <Avatar
                                            user={{
                                                name: row.person?.name ?? '?',
                                                avatarUrl: row.person?.avatarUrl ?? null,
                                            }}
                                        />
                                        <div className="min-w-0 flex-1 basis-40">
                                            {row.person ? (
                                                <Link
                                                    href={`/u/${row.person.handle}`}
                                                    className="font-semibold break-words"
                                                >
                                                    {row.person.name}
                                                </Link>
                                            ) : (
                                                <p className="font-semibold">{t('follow.profile_closed')}</p>
                                            )}
                                            {row.person && <p className="muted break-all">@{row.person.handle}</p>}
                                            {row.since && (
                                                <p className="muted">
                                                    <When text="follow.since" at={row.since} />
                                                </p>
                                            )}
                                            {row.status === 'pending' && (
                                                <p className="muted">{t('follow.status_pending')}</p>
                                            )}
                                            {row.paused && (
                                                <p className="muted label-icon">
                                                    <AppIcon name="pause" />
                                                    {row.pausedUntil ? (
                                                        <When text="follow.paused_until" at={row.pausedUntil} day />
                                                    ) : (
                                                        t('follow.status_paused')
                                                    )}
                                                </p>
                                            )}
                                            {row.mutual && (
                                                <p className="muted label-icon">
                                                    <AppIcon name="compare" />
                                                    {t('follow.mutual')}
                                                </p>
                                            )}
                                        </div>
                                        <div className="flex flex-wrap items-center gap-2">
                                            {!incoming && (
                                                <Checkbox
                                                    label={t('follow.select')}
                                                    aria-label={t('follow.select_label', {
                                                        name: row.person?.name ?? t('follow.profile_closed'),
                                                    })}
                                                    checked={chosen.includes(row.userId)}
                                                    onChange={(event) =>
                                                        setSelected(
                                                            event.target.checked
                                                                ? [...chosen, row.userId]
                                                                : chosen.filter((author) => author !== row.userId),
                                                        )
                                                    }
                                                />
                                            )}
                                            {!incoming && row.status === 'active' && (
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon="settings"
                                                    onClick={() => setEditing(row)}
                                                >
                                                    {t('follow.manage')}
                                                </Button>
                                            )}
                                            {!incoming && (
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon={row.status === 'pending' ? 'clear' : 'forbidden'}
                                                    busy={action.running === `stop-${row.id}`}
                                                    onClick={() =>
                                                        router.delete(
                                                            `/following/${row.userId}`,
                                                            visit(`stop-${row.id}`),
                                                        )
                                                    }
                                                >
                                                    {t(
                                                        row.status === 'pending'
                                                            ? 'follow.withdraw'
                                                            : 'follow.unfollow',
                                                    )}
                                                </Button>
                                            )}
                                            {filters.kind === 'requests' && (
                                                <Button
                                                    type="button"
                                                    icon="check"
                                                    busy={action.running === `approve-${row.id}`}
                                                    onClick={() =>
                                                        router.post(
                                                            `/followers/${row.id}/approval`,
                                                            {},
                                                            visit(`approve-${row.id}`),
                                                        )
                                                    }
                                                >
                                                    {t('follow.approve')}
                                                </Button>
                                            )}
                                            {incoming && (
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon="delete"
                                                    busy={action.running === `remove-${row.id}`}
                                                    onClick={() =>
                                                        router.delete(`/followers/${row.id}`, visit(`remove-${row.id}`))
                                                    }
                                                >
                                                    {t(filters.kind === 'requests' ? 'follow.refuse' : 'follow.remove')}
                                                </Button>
                                            )}
                                        </div>
                                    </li>
                                ))}
                            </ul>
                        )}
                    </GrowingList>
                )}
                {chosen.length > 0 && (
                    <Form title={t('follow.batch_title')} level={3} onSubmit={unfollow}>
                        <Switch
                            label={t('follow.keep_local')}
                            icon="save"
                            name="keep"
                            checked={keep}
                            onChange={(event) => setKeep(event.target.checked)}
                        />
                        <p className="muted">{t('follow.keep_local_hint')}</p>
                        <Button variant="danger" icon="forbidden" busy={action.running === 'batch'}>
                            {t('follow.unfollow_selected', { count: chosen.length })}
                        </Button>
                    </Form>
                )}
            </section>

            {former.list.length > 0 && <Former former={former} />}

            <Dialog
                open={editing !== null}
                title={t('follow.manage_title', { name: editing?.person?.name ?? t('follow.profile_closed') })}
                icon="settings"
                onClose={() => setEditing(null)}
            >
                {editing && (
                    <Manage
                        key={editing.id}
                        row={loaded.find((row) => row.id === editing.id) ?? editing}
                        tomorrow={tomorrow}
                        onDone={() => setEditing(null)}
                    />
                )}
            </Dialog>
        </>
    );
}

function Manage({ row, tomorrow, onDone }: { row: FollowRow; tomorrow: string; onDone: () => void }) {
    const t = useT();
    const action = useAction();
    const errors = usePage().props.errors;
    const [until, setUntil] = useState('');
    const form = useForm({
        topics: row.topics,
        hide_reposts: row.hideReposts,
        originals_only: row.originalsOnly,
    });
    // The row may sit beyond the first stretch, so the dialog closes rather than show it as it was.
    const options = (name: string) =>
        action.track(name, { ...AFRESH, preserveScroll: true, preserveState: true, onSuccess: onDone });

    return (
        <div className="form-stack">
            <Form
                title={t('follow.preferences_title')}
                level={3}
                intro={<p className="muted">{t('follow.preferences_hint')}</p>}
                onSubmit={() =>
                    form.put(`/following/${row.userId}`, {
                        ...AFRESH,
                        preserveScroll: true,
                        preserveState: true,
                        onSuccess: onDone,
                    })
                }
            >
                {row.offered.length > 0 && (
                    <fieldset>
                        <legend className="label">{t('follow.topics')}</legend>
                        {row.offered.map((topic) => (
                            <Checkbox
                                key={topic}
                                label={t(`interest.${topic}` as Key)}
                                checked={form.data.topics.includes(topic)}
                                onChange={(event) =>
                                    form.setData(
                                        'topics',
                                        event.target.checked
                                            ? [...form.data.topics, topic]
                                            : form.data.topics.filter((chosen) => chosen !== topic),
                                    )
                                }
                            />
                        ))}
                        <ErrorText>{(form.errors as Partial<Record<string, string>>).topics}</ErrorText>
                    </fieldset>
                )}
                <Switch
                    label={t('follow.hide_reposts')}
                    icon="hide"
                    name="hide_reposts"
                    checked={form.data.hide_reposts}
                    onChange={(event) => form.setData('hide_reposts', event.target.checked)}
                />
                <Switch
                    label={t('follow.originals_only')}
                    icon="about"
                    name="originals_only"
                    checked={form.data.originals_only}
                    onChange={(event) => form.setData('originals_only', event.target.checked)}
                />
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </Form>
            {row.paused ? (
                <Button
                    type="button"
                    icon="play"
                    busy={action.running === 'resume'}
                    onClick={() => router.delete(`/following/${row.userId}/pause`, options('resume'))}
                >
                    {t('follow.resume')}
                </Button>
            ) : (
                <Form
                    title={t('follow.pause_title')}
                    level={3}
                    onSubmit={() =>
                        router.put(`/following/${row.userId}/pause`, { until: until || null }, options('pause'))
                    }
                >
                    <DatePicker
                        label={t('follow.pause_until')}
                        name="until"
                        icon="reminders"
                        value={until}
                        min={tomorrow}
                        max={addDays(tomorrow, 730)}
                        onChange={setUntil}
                        error={errors.until}
                    />
                    <Button variant="secondary" icon="pause" busy={action.running === 'pause'}>
                        {t('follow.pause')}
                    </Button>
                </Form>
            )}
        </div>
    );
}

const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
    listeners.add(listener);

    return () => void listeners.delete(listener);
};

/** The kept list of this account; empty on the server, so both sides render alike. */
function useFormer() {
    const user = usePage().props.user?.id ?? 0;
    const stored = useSyncExternalStore(
        subscribe,
        () => JSON.stringify(formerFollows(user)),
        () => '[]',
    );

    return {
        list: JSON.parse(stored) as FormerFollow[],
        keep: (people: FormerFollow[]) => {
            keepFormerFollows(user, people);
            listeners.forEach((listener) => listener());
        },
    };
}

function Former({ former }: { former: ReturnType<typeof useFormer> }) {
    const t = useT();
    const id = useId();
    const action = useAction<number>();
    const errors = usePage().props.errors;
    const forget = (person: number) => former.keep(former.list.filter((kept) => kept.id !== person));

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card label-icon">
                <AppIcon name="history" />
                {t('follow.former_title')}
            </h2>
            <p className="muted">{t('follow.former_text')}</p>
            <ErrorText>{errors.follow}</ErrorText>
            <ul className="rows">
                {former.list.map((person) => (
                    <li key={person.id} className="row flex-wrap">
                        <div className="min-w-0 flex-1 basis-40">
                            <Link href={`/u/${person.handle}`} className="font-semibold break-words">
                                {person.name}
                            </Link>
                            <p className="muted break-all">@{person.handle}</p>
                        </div>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="rss"
                            busy={action.running === person.id}
                            aria-label={t('follow.follow_label', { name: person.name })}
                            onClick={() =>
                                router.post(
                                    '/following',
                                    { author: person.id },
                                    action.track(person.id, {
                                        ...AFRESH,
                                        preserveScroll: true,
                                        preserveState: true,
                                        onSuccess: () => forget(person.id),
                                    }),
                                )
                            }
                        >
                            {t('follow.follow')}
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="clear"
                            aria-label={t('follow.forget_label', { name: person.name })}
                            onClick={() => forget(person.id)}
                        >
                            {t('follow.forget')}
                        </Button>
                    </li>
                ))}
            </ul>
        </section>
    );
}

Following.layout = inFriends((_, t) => t('nav.following'));
