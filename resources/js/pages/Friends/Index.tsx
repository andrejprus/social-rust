import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { DeferredBlock } from '../../components/DeferredBlock';
import { Dialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { GrowingList } from '../../components/GrowingList';
import { Skeleton } from '../../components/Loading';
import { PersonRow } from '../../components/PersonRow';
import { Select } from '../../components/Select';
import { Button, buttonClass, EmptyState, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

export type FriendshipSource = 'profile' | 'mutual_friends' | 'introduction';

export interface FriendRow {
    id: number;
    person: PersonSummary;
    alias: string | null;
    pinned: boolean;
    muted: boolean;
    since: string;
    source: FriendshipSource;
    anniversary: number | null;
}

interface Reconnect {
    person: PersonSummary;
    alias: string | null;
    last: string | null;
}

interface Reminder {
    person: PersonSummary;
    alias: string | null;
    date: string;
}

export interface Waiting {
    id: number;
    introducer: PersonSummary;
    other: PersonSummary;
    expiresAt: string;
    agreed: boolean;
}

export default function FriendsIndex({
    friends,
    total,
    filters,
    reminders,
    reconnect,
    introductions,
    choices,
    circles,
}: {
    /** Absent where reading it failed. */
    friends?: { data: FriendRow[] };
    total: number;
    filters: { from: string; to: string; sort: string; circle: string; place: string; workplace: string };
    reminders: Reminder[];
    /** Arrives after the page. */
    reconnect?: Reconnect[];
    introductions: Waiting[];
    /** Arrives after the page. */
    choices?: PersonSummary[];
    circles: CircleSummary[];
}) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const errors = usePage().props.errors;
    const [introducing, setIntroducing] = useState(false);

    const fields: FilterField[] = [
        ...(circles.length > 0
            ? [
                  {
                      name: 'circle',
                      label: t('circles.filter_circle'),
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
        { name: 'place', label: t('friends.filter_place'), icon: 'map-pin', text: true },
        { name: 'workplace', label: t('friends.filter_workplace'), icon: 'briefcase', text: true },
        { name: 'from', label: t('friends.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('friends.filter_to'), icon: 'calendar', date: true },
        {
            name: 'sort',
            label: t('friends.sort'),
            icon: 'joined',
            options: [
                { value: '', label: t('friends.sort_name'), icon: 'user' },
                { value: 'newest', label: t('friends.sort_newest'), icon: 'move-down' },
                { value: 'oldest', label: t('friends.sort_oldest'), icon: 'move-up' },
                { value: 'recent', label: t('friends.sort_recent'), icon: 'messages' },
                { value: 'quiet', label: t('friends.sort_quiet'), icon: 'reminders' },
            ],
        },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/friends',
            filled(values),
            action.track('list', {
                only: ['friends', 'filters', 'status'],
                reset: ['friends'],
                preserveScroll: true,
                preserveState: true,
            }),
        );
    // Only what was answered: the friends already shown stay as far as they were read.
    const options = (name: string, prop: 'introductions' | 'reminders') =>
        action.track(name, { only: [prop, 'status', 'navigation'], preserveScroll: true, preserveState: true });
    const answer = (waiting: Waiting, agree: boolean) =>
        router.put(
            `/friends/introductions/${waiting.id}`,
            { agree },
            options(`answer-${waiting.id}-${agree}`, 'introductions'),
        );

    return (
        <>
            {introductions.length > 0 && (
                <section className="card-body form-stack" aria-labelledby={`${id}-introductions`}>
                    <h2 id={`${id}-introductions`} className="title-card label-icon">
                        <AppIcon name="user-plus" />
                        {t('friends.introductions_title')}
                    </h2>
                    <ErrorText>{errors.agree}</ErrorText>
                    <ul className="rows">
                        {introductions.map((waiting) => (
                            <PersonRow
                                key={waiting.id}
                                person={waiting.other}
                                actions={
                                    !waiting.agreed && (
                                        <>
                                            <Button
                                                type="button"
                                                icon="check"
                                                busy={action.running === `answer-${waiting.id}-true`}
                                                aria-label={t('friends.agree_label', { name: waiting.other.name })}
                                                onClick={() => answer(waiting, true)}
                                            >
                                                {t('friends.agree')}
                                            </Button>
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="clear"
                                                busy={action.running === `answer-${waiting.id}-false`}
                                                aria-label={t('friends.refuse_label', { name: waiting.other.name })}
                                                onClick={() => answer(waiting, false)}
                                            >
                                                {t('friends.refuse')}
                                            </Button>
                                        </>
                                    )
                                }
                            >
                                <p className="muted">{t('friends.introduced_by', { name: waiting.introducer.name })}</p>
                                {waiting.agreed && <p className="muted">{t('friends.waiting_for_them')}</p>}
                                <p className="muted">
                                    <When text="requests.lapses_on" at={waiting.expiresAt} />
                                </p>
                            </PersonRow>
                        ))}
                    </ul>
                </section>
            )}

            {reminders.length > 0 && (
                <section className="card-body form-stack" aria-labelledby={`${id}-reminders`}>
                    <h2 id={`${id}-reminders`} className="title-card label-icon">
                        <AppIcon name="reminders" />
                        {t('friends.reminders_title')}
                    </h2>
                    <ul className="rows">
                        {reminders.map((reminder) => (
                            <PersonRow
                                key={reminder.person.id}
                                person={reminder.person}
                                name={reminder.alias ?? reminder.person.name}
                                actions={
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="check"
                                        busy={action.running === `reminder-${reminder.person.id}`}
                                        aria-label={t('friends.dismiss_label', { name: reminder.person.name })}
                                        onClick={() =>
                                            router.delete(
                                                `/friends/${reminder.person.id}/reminder`,
                                                options(`reminder-${reminder.person.id}`, 'reminders'),
                                            )
                                        }
                                    >
                                        {t('friends.dismiss')}
                                    </Button>
                                }
                            >
                                <p className="muted">
                                    <When text="friends.write_since" at={reminder.date} day />
                                </p>
                            </PersonRow>
                        ))}
                    </ul>
                </section>
            )}

            <DeferredBlock name="reconnect">
                {() =>
                    reconnect && reconnect.length > 0 ? (
                        <section className="card-body form-stack" aria-labelledby={`${id}-reconnect`}>
                            <h2 id={`${id}-reconnect`} className="title-card label-icon">
                                <AppIcon name="messages" />
                                {t('friends.reconnect_title')}
                            </h2>
                            <p className="muted">{t('friends.reconnect_intro')}</p>
                            <ul className="rows">
                                {reconnect.map(({ person, alias, last }) => (
                                    <PersonRow
                                        key={person.id}
                                        person={person}
                                        name={alias ?? person.name}
                                        actions={
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="clear"
                                                busy={action.running === `reconnect-${person.id}`}
                                                aria-label={t('friends.reconnect_later_label', { name: person.name })}
                                                onClick={() =>
                                                    router.delete(
                                                        `/friends/${person.id}/reconnect`,
                                                        action.track(`reconnect-${person.id}`, {
                                                            only: ['reconnect', 'status', 'navigation'],
                                                            preserveScroll: true,
                                                            preserveState: true,
                                                        }),
                                                    )
                                                }
                                            >
                                                {t('friends.reconnect_later')}
                                            </Button>
                                        }
                                    >
                                        <p className="muted">
                                            {last ? (
                                                <When text="friends.reconnect_last" at={last} />
                                            ) : (
                                                t('friends.reconnect_never')
                                            )}
                                        </p>
                                    </PersonRow>
                                ))}
                            </ul>
                        </section>
                    ) : null
                }
            </DeferredBlock>

            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {t('friends.list_title', { count: total })}
                </h2>
                {total > 1 && (
                    <Button type="button" variant="secondary" icon="user-plus" onClick={() => setIntroducing(true)}>
                        {t('friends.introduce')}
                    </Button>
                )}
                <FilterPanel
                    fields={fields}
                    value={filters}
                    busy={action.running === 'list'}
                    status={(values) => <LiveCount url="/friends/count" values={values} total={total} />}
                    onApply={apply}
                />
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : total === 0 ? (
                    <EmptyState icon="friends" title={t('friends.empty_title')} text={t('friends.empty_text')}>
                        <Link href="/friends/requests" className={buttonClass('secondary')}>
                            <AppIcon name="user-plus" />
                            {t('friends.requests')}
                        </Link>
                    </EmptyState>
                ) : (
                    <GrowingList
                        name="friends"
                        items={friends?.data}
                        empty={<p className="muted">{t('filter.none')}</p>}
                    >
                        {(rows) => (
                            <ul className="rows">
                                {rows.map((row) => (
                                    <PersonRow
                                        key={row.id}
                                        person={row.person}
                                        name={row.alias ?? row.person.name}
                                        actions={
                                            <Link
                                                href={`/friends/${row.person.id}`}
                                                className={buttonClass('secondary')}
                                                aria-label={t('friends.manage_label', { name: row.person.name })}
                                            >
                                                <AppIcon name="settings" />
                                                {t('friends.details')}
                                            </Link>
                                        }
                                    >
                                        {row.alias && <p className="muted break-words">{row.person.name}</p>}
                                        <p className="muted">
                                            <When text="friends.since" at={row.since} />
                                        </p>
                                        {row.pinned && (
                                            <p className="muted label-icon">
                                                <AppIcon name="pin" />
                                                {t('friends.pinned')}
                                            </p>
                                        )}
                                        {row.muted && (
                                            <p className="muted label-icon">
                                                <AppIcon name="hide" />
                                                {t('friends.muted')}
                                            </p>
                                        )}
                                        {row.anniversary !== null && (
                                            <p className="label-icon">
                                                <AppIcon name="birthday" />
                                                {t('friends.anniversary', { years: row.anniversary })}
                                            </p>
                                        )}
                                    </PersonRow>
                                ))}
                            </ul>
                        )}
                    </GrowingList>
                )}
            </section>

            <Dialog
                open={introducing}
                title={t('friends.introduce')}
                icon="user-plus"
                onClose={() => setIntroducing(false)}
            >
                <DeferredBlock name="choices">
                    {() => <Introduce choices={choices ?? []} onDone={() => setIntroducing(false)} />}
                </DeferredBlock>
            </Dialog>
        </>
    );
}

function Introduce({ choices, onDone }: { choices: PersonSummary[]; onDone: () => void }) {
    const t = useT();
    const form = useForm({ first: '', second: '' });
    const errors = form.errors as Partial<Record<string, string>>;
    const people = [
        { value: '', label: t('friends.choose_friend'), icon: 'user' as const },
        ...choices.map((person) => ({
            value: String(person.id),
            label: `${person.name} (@${person.handle})`,
            icon: 'user' as const,
        })),
    ];

    return (
        <Form
            title={t('friends.introduce_title')}
            level={3}
            intro={<p className="muted">{t('friends.introduce_text')}</p>}
            onSubmit={() =>
                form.post('/friends/introductions', {
                    only: ['introductions', 'status', 'navigation'],
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: onDone,
                })
            }
        >
            <Select
                label={t('friends.introduce_first')}
                name="first"
                icon="user"
                value={form.data.first}
                options={people}
                onChange={(value) => form.setData('first', value)}
                error={errors.first}
            />
            <Select
                label={t('friends.introduce_second')}
                name="second"
                icon="user"
                value={form.data.second}
                options={people}
                onChange={(value) => form.setData('second', value)}
                error={errors.second}
            />
            <Button icon="send" busy={form.processing}>
                {t('friends.introduce_submit')}
            </Button>
        </Form>
    );
}

FriendsIndex.layout = inFriends((_, t) => t('nav.friends'));
