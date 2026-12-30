import { Link, useRemember } from '@inertiajs/react';
import { useId, useState, type ReactNode } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { CircleFields, type CircleValues } from '../../components/CircleFields';
import { CircleMark } from '../../components/CircleMark';
import { Confirmation } from '../../components/Confirmation';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { PickList } from '../../components/PickList';
import { Select } from '../../components/Select';
import { Button, buttonClass } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useConfirmed } from '../../lib/confirmed';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleColor, CircleSummary, CircleSymbol, PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

export interface CircleDetails {
    id: number;
    name: string;
    color: CircleColor;
    symbol: CircleSymbol;
    restricted: boolean;
    includeNewFriends: boolean;
    pinned: boolean;
}

interface Change {
    id: number;
    person: PersonSummary | null;
    action: 'added' | 'removed';
    automatic: boolean;
    reverted: boolean;
    at: string;
}

interface History {
    items: Change[];
    total: number;
    previous: string | null;
    next: string | null;
}

export default function CircleShow({
    circle,
    members,
    schools,
    outsiders,
    others,
    history,
    undo,
    usage,
}: {
    circle: CircleDetails;
    members: PersonSummary[];
    /** The schools of the members, as far as they share them. */
    schools?: Record<number, string[]>;
    outsiders: PersonSummary[];
    others: CircleSummary[];
    history: History;
    /** The last action of the owner that can still be taken back. */
    undo: string | null;
    usage: Key[];
}) {
    const t = useT();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'history');
    const base = `/circles/${circle.id}`;

    return (
        <>
            <p className="flex flex-wrap items-center gap-2">
                <CircleMark color={circle.color} symbol={circle.symbol} />
                <Link href="/circles" className="link">
                    <AppIcon name="back" />
                    {t('circles.back')}
                </Link>
            </p>
            <Details circle={circle} />
            <Members base={base} members={members} schools={schools ?? {}} others={others} />
            <Add base={base} outsiders={outsiders} />
            <Card title={t('circles.history_title')} icon="history">
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : history.items.length === 0 ? (
                    <p className="muted">{t('circles.history_empty')}</p>
                ) : (
                    <ul className="rows">
                        {history.items.map((change) => {
                            const name = change.person?.name ?? t('privacy.excluded_hidden');

                            return (
                                <li key={change.id} className="row">
                                    <AppIcon name={change.action === 'added' ? 'create' : 'delete'} />
                                    <div className="min-w-0 flex-1">
                                        <p className="break-words">{t(`circles.change_${change.action}`, { name })}</p>
                                        <p className="muted">
                                            <When text="circles.changed_at" at={change.at} time />
                                        </p>
                                        {change.automatic && <p className="muted">{t('circles.change_automatic')}</p>}
                                        {change.reverted && <p className="muted">{t('circles.change_reverted')}</p>}
                                    </div>
                                </li>
                            );
                        })}
                    </ul>
                )}
                <Pager
                    label={t('circles.history_title')}
                    previous={history.previous}
                    next={history.next}
                    visit={action.track('history')}
                />
                {undo && <Undo base={base} batch={undo} />}
            </Card>
            <Card title={t('circles.usage_title')} icon="list-check">
                {usage.length === 0 ? (
                    <p className="muted">{t('circles.unused')}</p>
                ) : (
                    <ul className="rows">
                        {usage.map((key) => (
                            <li key={key} className="row">
                                <AppIcon name="check" />
                                {t(key)}
                            </li>
                        ))}
                    </ul>
                )}
            </Card>
            <Delete base={base} name={circle.name} others={others} />
        </>
    );
}

function Card({ title, icon, children }: { title: string; icon: IconName; children: ReactNode }) {
    const id = useId();

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card label-icon">
                <AppIcon name={icon} />
                {title}
            </h2>
            {children}
        </section>
    );
}

function Details({ circle }: { circle: CircleDetails }) {
    const t = useT();
    const change = useConfirmed();
    const [values, setValues] = useRemember<CircleValues>(
        {
            name: circle.name,
            color: circle.color,
            symbol: circle.symbol,
            restricted: circle.restricted,
            include_new_friends: circle.includeNewFriends,
            pinned: circle.pinned,
        },
        `circle:${circle.id}`,
    );

    return (
        <FormCard
            title={t('circles.details_title')}
            onSubmit={() => change.send('put', `/circles/${circle.id}`, values)}
            after={<Confirmation of={change} />}
        >
            <CircleFields values={values} onChange={setValues} />
            <Button icon="save" busy={change.busy}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}

function Members({
    base,
    members,
    schools,
    others,
}: {
    base: string;
    members: PersonSummary[];
    schools: Record<number, string[]>;
    others: CircleSummary[];
}) {
    const t = useT();
    const change = useConfirmed();
    const [selected, setSelected] = useState<number[]>([]);
    const [target, setTarget] = useState('');
    // Somebody taken off meanwhile is no longer selected.
    const chosen = selected.filter((id) => members.some((person) => person.id === id));
    const done = { onSuccess: () => setSelected([]) };
    const [school, setSchool] = useState('');
    const names = [...new Set(Object.values(schools).flat())].sort();
    const listed = school ? members.filter((person) => schools[person.id]?.includes(school)) : members;

    return (
        <Card title={t('circles.members_title', { count: members.length })} icon="friends">
            {members.length === 0 ? (
                <p className="muted">{t('circles.members_empty')}</p>
            ) : (
                <>
                    {names.length > 0 && (
                        <Select
                            label={t('circles.by_school')}
                            name="school"
                            icon="school"
                            value={school}
                            options={[
                                { value: '', label: t('circles.every_school'), icon: 'list-check' },
                                ...names.map((name) => ({ value: name, label: name, icon: 'school' as const })),
                            ]}
                            onChange={setSchool}
                        />
                    )}
                    <ul className="rows">
                        {listed.map((person) => (
                            <li key={person.id} className="row flex-wrap">
                                <Link href={`/u/${person.handle}`} className="link break-all">
                                    <AppIcon name="user" />
                                    {person.name}
                                </Link>
                                {schools[person.id] && (
                                    <span className="muted break-words">{schools[person.id].join(', ')}</span>
                                )}
                            </li>
                        ))}
                    </ul>
                    <FormCard
                        title={t('circles.select_title')}
                        onSubmit={() =>
                            target
                                ? change.send('post', `${base}/transfers`, { to: Number(target), ids: chosen }, done)
                                : change.send('delete', `${base}/members`, { ids: chosen }, done)
                        }
                    >
                        <PickList
                            label={t('circles.select_members')}
                            people={members}
                            selected={chosen}
                            onChange={setSelected}
                        />
                        {others.length > 0 && (
                            <Select
                                label={t('circles.move_to')}
                                name="to"
                                icon="move"
                                value={target}
                                options={[
                                    { value: '', label: t('circles.move_nowhere'), icon: 'delete' },
                                    ...others.map((other) => ({
                                        value: String(other.id),
                                        label: other.name,
                                        icon: 'circles' as const,
                                    })),
                                ]}
                                onChange={setTarget}
                            />
                        )}
                        <Button
                            icon={target ? 'move' : 'delete'}
                            variant={target ? 'primary' : 'danger'}
                            busy={change.busy}
                            disabled={chosen.length === 0}
                        >
                            {target ? t('circles.move') : t('circles.remove_selected')}
                        </Button>
                    </FormCard>
                </>
            )}
            <Confirmation of={change} />
        </Card>
    );
}

function Add({ base, outsiders }: { base: string; outsiders: PersonSummary[] }) {
    const t = useT();
    const change = useConfirmed();
    const [selected, setSelected] = useState<number[]>([]);
    const chosen = selected.filter((id) => outsiders.some((person) => person.id === id));

    if (outsiders.length === 0) {
        return (
            <Card title={t('circles.add_title')} icon="user-plus">
                <p className="muted">{t('circles.add_nobody')}</p>
                <Link href="/friends" className={buttonClass('secondary')}>
                    <AppIcon name="friends" />
                    {t('friends.all')}
                </Link>
            </Card>
        );
    }

    return (
        <FormCard
            title={t('circles.add_title')}
            intro={<p className="muted">{t('circles.add_hint')}</p>}
            onSubmit={() =>
                change.send('post', `${base}/members`, { ids: chosen }, { onSuccess: () => setSelected([]) })
            }
            after={<Confirmation of={change} />}
        >
            <PickList label={t('circles.choose_friends')} people={outsiders} selected={chosen} onChange={setSelected} />
            <Button icon="create" busy={change.busy} disabled={chosen.length === 0}>
                {t('circles.add')}
            </Button>
        </FormCard>
    );
}

function Undo({ base, batch }: { base: string; batch: string }) {
    const t = useT();
    const change = useConfirmed();

    return (
        <>
            <Button
                type="button"
                variant="secondary"
                icon="undo"
                busy={change.busy}
                onClick={() => change.send('post', `${base}/reversal`, { batch })}
            >
                {t('circles.undo')}
            </Button>
            <Confirmation of={change} />
        </>
    );
}

function Delete({ base, name, others }: { base: string; name: string; others: CircleSummary[] }) {
    const t = useT();
    const change = useConfirmed();
    const [asking, setAsking] = useState(false);
    const [replacement, setReplacement] = useState('');

    return (
        <Card title={t('circles.delete_title')} icon="delete">
            <p className="muted">{t('circles.delete_text')}</p>
            {others.length > 0 && (
                <Select
                    label={t('circles.replacement')}
                    name="replacement"
                    icon="circles"
                    value={replacement}
                    options={[
                        { value: '', label: t('circles.replacement_none'), icon: 'forbidden' },
                        ...others.map((other) => ({
                            value: String(other.id),
                            label: other.name,
                            icon: 'circles' as const,
                        })),
                    ]}
                    onChange={setReplacement}
                />
            )}
            <Button type="button" variant="danger" icon="delete" busy={change.busy} onClick={() => setAsking(true)}>
                {t('circles.delete')}
            </Button>
            <ConfirmDialog
                open={asking}
                title={t('circles.delete_question', { name })}
                text={t('circles.delete_text')}
                confirmLabel={t('circles.delete')}
                icon="delete"
                busy={change.busy}
                onClose={() => setAsking(false)}
                onConfirm={() => {
                    setAsking(false);
                    change.send('delete', base, replacement ? { replacement: Number(replacement) } : {});
                }}
            />
            <Confirmation of={change} />
        </Card>
    );
}

CircleShow.layout = inFriends<{ circle: CircleDetails }>(({ circle }) => circle.name);
