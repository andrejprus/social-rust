import { Link, router, useRemember } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { CircleFields, emptyCircle } from '../../components/CircleFields';
import { CircleMark } from '../../components/CircleMark';
import { Confirmation } from '../../components/Confirmation';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { FormCard } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { PersonRow } from '../../components/PersonRow';
import { Button, buttonClass, EmptyState } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useConfirmed } from '../../lib/confirmed';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

interface Friends {
    items: { person: PersonSummary; circles: string[] }[];
    total: number;
    previous: string | null;
    next: string | null;
}

export default function CirclesIndex({
    circles,
    friends,
    total,
    filters,
}: {
    circles: CircleSummary[];
    friends: Friends;
    total: number;
    filters: { circle: string; membership: string };
}) {
    const t = useT();
    const id = useId();
    const finder = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const creation = useConfirmed();
    const [values, setValues] = useRemember(emptyCircle, 'circle-new');

    const fields: FilterField[] = [
        {
            name: 'circle',
            label: t('circles.filter_circle'),
            icon: 'circles',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                { value: 'none', label: t('circles.filter_none'), icon: 'user' },
                ...circles.map((circle) => ({
                    value: String(circle.id),
                    label: circle.name,
                    icon: 'circles' as const,
                })),
            ],
        },
        {
            name: 'membership',
            label: t('circles.filter_membership'),
            icon: 'list-check',
            options: [
                { value: '', label: t('circles.filter_in'), icon: 'check' },
                { value: 'out', label: t('circles.filter_out'), icon: 'forbidden' },
            ],
        },
    ];
    const apply = (next: FilterValues) =>
        router.get(
            '/circles',
            filled(next),
            action.track('list', {
                only: ['friends', 'filters', 'total', 'status'],
                preserveScroll: true,
                preserveState: true,
            }),
        );

    return (
        <>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="circles" />
                    {t('circles.yours')}
                </h2>
                <p className="muted">{t('circles.intro')}</p>
                {circles.length === 0 ? (
                    <EmptyState icon="circles" title={t('circles.empty_title')} text={t('circles.empty_text')} />
                ) : (
                    <ul className="rows">
                        {circles.map((circle) => (
                            <li key={circle.id} className="row flex-wrap">
                                <CircleMark color={circle.color} symbol={circle.symbol} />
                                <div className="min-w-0 flex-1 basis-40">
                                    <h3 className="font-semibold break-words">{circle.name}</h3>
                                    <p className="muted">{t('circles.members_count', { count: circle.count })}</p>
                                    {circle.restricted && (
                                        <p className="muted label-icon">
                                            <AppIcon name="lock" />
                                            {t('circles.restricted')}
                                        </p>
                                    )}
                                    {circle.includeNewFriends && (
                                        <p className="muted label-icon">
                                            <AppIcon name="user-plus" />
                                            {t('circles.include_new_friends')}
                                        </p>
                                    )}
                                </div>
                                <Link
                                    href={`/circles/${circle.id}`}
                                    className={buttonClass('secondary')}
                                    aria-label={t('circles.open_label', { name: circle.name })}
                                >
                                    <AppIcon name="forward" />
                                    {t('circles.open')}
                                </Link>
                            </li>
                        ))}
                    </ul>
                )}
                {circles.length > 0 && (
                    <Link href="/circles/compare" className="link">
                        <AppIcon name="compare" />
                        {t('circles.compare')}
                    </Link>
                )}
            </section>

            <FormCard
                title={t('circles.create_title')}
                onSubmit={() => creation.send('post', '/circles', values, { onSuccess: () => setValues(emptyCircle) })}
                after={<Confirmation of={creation} />}
            >
                <CircleFields values={values} onChange={setValues} />
                <Button icon="create" busy={creation.busy}>
                    {t('circles.create')}
                </Button>
            </FormCard>

            <section className="card-body form-stack" aria-labelledby={finder}>
                <h2 id={finder} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {t('circles.find_title')}
                </h2>
                <FilterPanel
                    fields={fields}
                    value={filters}
                    busy={action.running === 'list'}
                    status={(next) => <LiveCount url="/circles/count" values={next} total={total} />}
                    onApply={apply}
                />
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : total === 0 ? (
                    <p className="muted">{t('friends.empty_text')}</p>
                ) : friends.items.length === 0 ? (
                    <p className="muted">{t('filter.none')}</p>
                ) : (
                    <ul className="rows">
                        {friends.items.map(({ person, circles: joined }) => (
                            <PersonRow key={person.id} person={person}>
                                <p className="muted break-words">
                                    {joined.length > 0 ? joined.join(', ') : t('circles.in_none')}
                                </p>
                            </PersonRow>
                        ))}
                    </ul>
                )}
                <Pager
                    label={t('circles.find_title')}
                    previous={friends.previous}
                    next={friends.next}
                    visit={action.track('list')}
                />
            </section>
        </>
    );
}

CirclesIndex.layout = inFriends((_, t) => t('nav.circles'));
