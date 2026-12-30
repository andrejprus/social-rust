import { router, useForm, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { DatePicker } from '../../components/DatePicker';
import { Dialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { PersonRow } from '../../components/PersonRow';
import { ProfileDetails } from '../../components/ProfileDetails';
import { Tabs } from '../../components/Tabs';
import { Avatar, Button, EmptyState, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { addDays } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { useQuietPoll } from '../../lib/poll';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary, PublicCard } from '../../types';
import { inFriends } from '../../layouts/frames';

export type RequestTab = 'incoming' | 'later' | 'outgoing';

export interface RequestRow {
    id: number;
    person: PersonSummary;
    intro: string | null;
    sentAt: string;
    expiresAt: string;
    snoozedUntil: string | null;
    mutual: number;
    preview: PublicCard | null;
}

export interface Requests {
    items: RequestRow[];
    total: number;
    previous: string | null;
    next: string | null;
}

const REFRESH_MS = 30_000;

export default function FriendRequests({
    tab,
    requests,
    filters,
    counts,
    today,
    circles,
}: {
    tab: RequestTab;
    requests: Requests;
    filters: { from: string; to: string; mutual: string; circle: string };
    counts: Record<RequestTab, number>;
    today: string;
    circles: CircleSummary[];
}) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const errors = usePage().props.errors;
    // Requests made or taken back meanwhile show up without a reload.
    useQuietPoll(REFRESH_MS, { only: ['requests', 'counts'] });
    // Requests made or taken back meanwhile show up without a reload.
    useQuietPoll(REFRESH_MS, { only: ['requests', 'counts'] });
    const [shown, setShown] = useState<number | null>(null);
    const [later, setLater] = useState<number | null>(null);
    const [declining, setDeclining] = useState<number | null>(null);
    const byId = (wanted: number | null) => requests.items.find((row) => row.id === wanted);
    const preview = byId(shown);
    const postponed = byId(later);
    const declined = byId(declining);

    const fields: FilterField[] = [
        { name: 'from', label: t('requests.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('requests.filter_to'), icon: 'calendar', date: true },
        {
            name: 'mutual',
            label: t('requests.filter_mutual'),
            icon: 'friends',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                { value: 'yes', label: t('requests.filter_has_mutual'), icon: 'friends' },
            ],
        },
        ...(circles.length > 0
            ? [
                  {
                      name: 'circle',
                      label: t('requests.filter_circle'),
                      icon: 'circles' as const,
                      options: [
                          { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const },
                          ...circles.map((circle) => ({
                              value: String(circle.id),
                              label: circle.name,
                              icon: 'circles' as const,
                          })),
                      ],
                  },
              ]
            : []),
    ];
    const visit = (to: RequestTab, values: FilterValues) =>
        router.get(
            '/friends/requests',
            { ...(to === 'incoming' ? {} : { tab: to }), ...filled(values) },
            action.track('list', {
                only: ['tab', 'requests', 'filters', 'counts', 'status'],
                preserveScroll: true,
                preserveState: true,
            }),
        );
    const options = (name: string) =>
        action.track(name, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => setDeclining(null),
        });
    const accept = (row: RequestRow) =>
        router.post(`/friends/requests/${row.id}/acceptance`, {}, options(`accept-${row.id}`));
    const decline = (row: RequestRow, forbid: boolean) =>
        router.post(`/friends/requests/${row.id}/refusal`, { forbid }, options(`decline-${row.id}-${forbid}`));

    return (
        <>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="user-plus" />
                    {t('requests.list_title')}
                </h2>
                <Tabs<RequestTab>
                    label={t('requests.list_title')}
                    value={tab}
                    onChange={(next) => visit(next, filters)}
                    tabs={[
                        {
                            id: 'incoming',
                            label: t('requests.incoming', { count: counts.incoming }),
                            icon: 'user-plus',
                        },
                        { id: 'later', label: t('requests.later', { count: counts.later }), icon: 'reminders' },
                        { id: 'outgoing', label: t('requests.outgoing', { count: counts.outgoing }), icon: 'send' },
                    ]}
                >
                    <div className="form-stack">
                        <FilterPanel
                            fields={fields}
                            value={filters}
                            busy={action.running === 'list'}
                            status={(values) => (
                                <LiveCount
                                    url={`/friends/requests/count?tab=${tab}`}
                                    values={values}
                                    total={counts[tab]}
                                />
                            )}
                            onApply={(values) => visit(tab, values)}
                        />
                        <ErrorText>{errors.request ?? errors.until}</ErrorText>
                        {refreshing ? (
                            <Skeleton shape="list" />
                        ) : counts[tab] === 0 ? (
                            <EmptyState
                                icon="user-plus"
                                title={t(`requests.empty_${tab}`)}
                                text={t(`requests.empty_${tab}_text`)}
                            />
                        ) : requests.items.length === 0 ? (
                            <p className="muted">{t('filter.none')}</p>
                        ) : (
                            <ul className="rows">
                                {requests.items.map((row) => (
                                    <PersonRow
                                        key={row.id}
                                        person={row.person}
                                        actions={
                                            tab === 'outgoing' ? (
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon="clear"
                                                    busy={action.running === `cancel-${row.id}`}
                                                    aria-label={t('requests.cancel_label', { name: row.person.name })}
                                                    onClick={() =>
                                                        router.delete(
                                                            `/friends/requests/${row.id}`,
                                                            options(`cancel-${row.id}`),
                                                        )
                                                    }
                                                >
                                                    {t('requests.cancel')}
                                                </Button>
                                            ) : (
                                                <>
                                                    <Button
                                                        type="button"
                                                        icon="check"
                                                        busy={action.running === `accept-${row.id}`}
                                                        aria-label={t('requests.accept_label', {
                                                            name: row.person.name,
                                                        })}
                                                        onClick={() => accept(row)}
                                                    >
                                                        {t('requests.accept')}
                                                    </Button>
                                                    <Button
                                                        type="button"
                                                        variant="secondary"
                                                        icon="clear"
                                                        aria-label={t('requests.decline_label', {
                                                            name: row.person.name,
                                                        })}
                                                        onClick={() => setDeclining(row.id)}
                                                    >
                                                        {t('requests.decline')}
                                                    </Button>
                                                    {tab === 'later' ? (
                                                        <Button
                                                            type="button"
                                                            variant="secondary"
                                                            icon="refresh"
                                                            busy={action.running === `back-${row.id}`}
                                                            aria-label={t('requests.back_label', {
                                                                name: row.person.name,
                                                            })}
                                                            onClick={() =>
                                                                router.delete(
                                                                    `/friends/requests/${row.id}/snooze`,
                                                                    options(`back-${row.id}`),
                                                                )
                                                            }
                                                        >
                                                            {t('requests.back')}
                                                        </Button>
                                                    ) : (
                                                        <Button
                                                            type="button"
                                                            variant="secondary"
                                                            icon="calendar"
                                                            aria-label={t('requests.postpone_label', {
                                                                name: row.person.name,
                                                            })}
                                                            onClick={() => setLater(row.id)}
                                                        >
                                                            {t('requests.postpone')}
                                                        </Button>
                                                    )}
                                                    <Button
                                                        type="button"
                                                        variant="secondary"
                                                        icon="reveal"
                                                        aria-label={t('requests.preview_label', {
                                                            name: row.person.name,
                                                        })}
                                                        onClick={() => setShown(row.id)}
                                                    >
                                                        {t('requests.preview')}
                                                    </Button>
                                                </>
                                            )
                                        }
                                    >
                                        {row.intro && <p className="break-words">{row.intro}</p>}
                                        <p className="muted">
                                            <When text="requests.sent_on" at={row.sentAt} />
                                        </p>
                                        <p className="muted">
                                            <When text="requests.lapses_on" at={row.expiresAt} />
                                        </p>
                                        {row.snoozedUntil && (
                                            <p className="muted">
                                                <When text="requests.postponed_until" at={row.snoozedUntil} day />
                                            </p>
                                        )}
                                        {row.mutual > 0 && (
                                            <p className="muted label-icon">
                                                <AppIcon name="friends" />
                                                {t('friends.mutual', { count: row.mutual })}
                                            </p>
                                        )}
                                    </PersonRow>
                                ))}
                            </ul>
                        )}
                        <Pager
                            label={t('requests.list_title')}
                            previous={requests.previous}
                            next={requests.next}
                            visit={action.track('list')}
                        />
                    </div>
                </Tabs>
            </section>

            <Dialog
                open={!!preview}
                title={t('requests.preview_title', { name: preview?.person.name ?? '' })}
                icon="reveal"
                onClose={() => setShown(null)}
            >
                {preview && (
                    <div className="form-stack">
                        <div className="flex flex-col items-center gap-2 text-center">
                            <Avatar user={preview.person} className="avatar-large" />
                            <p className="font-semibold break-words">{preview.person.name}</p>
                            <p className="muted break-all">@{preview.person.handle}</p>
                        </div>
                        {preview.preview ? (
                            <ProfileDetails card={preview.preview} />
                        ) : (
                            <p className="muted">{t('requests.preview_hidden')}</p>
                        )}
                    </div>
                )}
            </Dialog>
            <Dialog
                open={!!declined}
                title={t('requests.decline_label', { name: declined?.person.name ?? '' })}
                icon="clear"
                onClose={() => setDeclining(null)}
            >
                {declined && (
                    <div className="form-stack">
                        <p className="muted">{t('requests.decline_text')}</p>
                        <Button
                            type="button"
                            icon="clear"
                            data-initial-focus
                            busy={action.running === `decline-${declined.id}-false`}
                            onClick={() => decline(declined, false)}
                        >
                            {t('requests.decline')}
                        </Button>
                        <Button
                            type="button"
                            variant="danger"
                            icon="forbidden"
                            busy={action.running === `decline-${declined.id}-true`}
                            onClick={() => decline(declined, true)}
                        >
                            {t('requests.decline_forbid')}
                        </Button>
                    </div>
                )}
            </Dialog>
            <Dialog
                open={!!postponed}
                title={t('requests.postpone_label', { name: postponed?.person.name ?? '' })}
                icon="calendar"
                onClose={() => setLater(null)}
            >
                {postponed && <Postpone row={postponed} today={today} onDone={() => setLater(null)} />}
            </Dialog>
        </>
    );
}

function Postpone({ row, today, onDone }: { row: RequestRow; today: string; onDone: () => void }) {
    const t = useT();
    const form = useForm({ until: '' });

    return (
        <Form
            title={t('requests.postpone_title')}
            level={3}
            intro={<p className="muted">{t('requests.postpone_text')}</p>}
            onSubmit={() =>
                form.put(`/friends/requests/${row.id}/snooze`, {
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: onDone,
                })
            }
        >
            <DatePicker
                label={t('requests.postpone_date')}
                name="until"
                icon="calendar"
                value={form.data.until}
                min={addDays(today, 1)}
                max={row.expiresAt.slice(0, 10)}
                onChange={(until) => form.setData('until', until)}
                error={form.errors.until}
            />
            <Button icon="check" busy={form.processing}>
                {t('requests.postpone')}
            </Button>
        </Form>
    );
}

FriendRequests.layout = inFriends((_, t) => t('friends.requests'));
