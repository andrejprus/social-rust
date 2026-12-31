import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { FormCard } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { Select } from '../../components/Select';
import { Avatar, Button, buttonClass, EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

interface Side {
    id: number;
    name: string;
    total: number;
    unique: number;
    only: { id: string; author: string; excerpt: string }[];
    oldest: string | null;
    empty: string | null;
}

interface Props {
    sets: { id: number; name: string }[];
    comparison: {
        first: Side;
        second: Side;
        authors: PersonSummary[];
        days: { day: string; first: number; second: number }[];
        capped: boolean;
    } | null;
    chosen: { a: number | null; b: number | null };
    days: number;
}

function SideCard({ side }: { side: Side }) {
    const t = useT();
    const id = `side-${side.id}`;

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card break-words">
                {side.name}
            </h2>
            <p className="chips">
                <span className="status status-quiet">
                    <AppIcon name="posts" />
                    {t('feedsets.compare_total', { count: side.total })}
                </span>
                <span className="status status-quiet">
                    <AppIcon name="star" />
                    {t('feedsets.compare_unique', { count: side.unique })}
                </span>
            </p>
            {side.oldest && (
                <p className="muted">
                    <When text="feedsets.compare_oldest" at={side.oldest} />
                </p>
            )}
            {side.empty && (
                <p className="status status-warn">
                    <AppIcon name="error" />
                    {t(
                        side.empty === 'no_sources'
                            ? 'feedsets.sources_none'
                            : (`feed.empty_${side.empty}_text` as Key),
                    )}
                </p>
            )}
            <h3 className="font-semibold">{t('feedsets.compare_only', { name: side.name })}</h3>
            {side.only.length === 0 && <p className="muted">{t('feedsets.compare_only_none')}</p>}
            <ul className="form-stack">
                {side.only.map((post) => (
                    <li key={post.id}>
                        <Link href={`/posts/${post.id}`} className="link break-words">
                            {post.author}
                        </Link>
                        <p className="muted break-words">{post.excerpt}</p>
                    </li>
                ))}
            </ul>
        </section>
    );
}

export default function FeedSetCompare({ sets, comparison, chosen, days }: Props) {
    const t = useT();
    const action = useAction<'compare'>();
    const [first, setFirst] = useState(String(chosen.a ?? sets[0]?.id ?? ''));
    const [second, setSecond] = useState(String(chosen.b ?? sets[1]?.id ?? ''));
    const loading = useLatched(action.running === 'compare');
    const options = sets.map((set) => ({ value: String(set.id), label: set.name, icon: 'list' as const }));

    return (
        <>
            <h1 className="title-page">{t('feedsets.compare')}</h1>
            <p className="muted">{t('feedsets.compare_intro', { days })}</p>
            {sets.length < 2 ? (
                <EmptyState icon="compare" title={t('feedsets.compare')} text={t('feedsets.compare_need')} />
            ) : (
                <FormCard
                    title={t('feedsets.compare')}
                    method="get"
                    action="/feed/sets/compare"
                    onSubmit={() =>
                        router.get(
                            '/feed/sets/compare',
                            { a: first, b: second, zone: Intl.DateTimeFormat().resolvedOptions().timeZone },
                            action.track('compare', {
                                only: ['comparison', 'chosen'],
                                preserveState: true,
                                preserveScroll: true,
                            }),
                        )
                    }
                >
                    <Select
                        label={t('feedsets.compare_first')}
                        icon="list"
                        value={first}
                        options={options}
                        onChange={setFirst}
                    />
                    <Select
                        label={t('feedsets.compare_second')}
                        icon="list"
                        value={second}
                        options={options}
                        onChange={setSecond}
                    />
                    <Button icon="compare" busy={action.running === 'compare'}>
                        {t('feedsets.compare_run')}
                    </Button>
                </FormCard>
            )}
            {loading && <Skeleton shape="list" />}
            {!loading && comparison && (
                <>
                    {comparison.capped && <p className="muted">{t('feedsets.compare_capped')}</p>}
                    <SideCard side={comparison.first} />
                    <SideCard side={comparison.second} />
                    <section className="card-body form-stack" aria-labelledby="shared-authors">
                        <h2 id="shared-authors" className="title-card label-icon">
                            <AppIcon name="friends" />
                            {t('feedsets.compare_authors')}
                        </h2>
                        {comparison.authors.length === 0 && (
                            <p className="muted">{t('feedsets.compare_authors_none')}</p>
                        )}
                        <ul className="form-stack">
                            {comparison.authors.map((person) => (
                                <li key={person.id} className="row">
                                    <Avatar user={person} />
                                    <span className="min-w-0 break-words">{person.name}</span>
                                </li>
                            ))}
                        </ul>
                    </section>
                    <section className="card-body form-stack" aria-labelledby="by-day">
                        <h2 id="by-day" className="title-card label-icon">
                            <AppIcon name="calendar" />
                            {t('feedsets.compare_days')}
                        </h2>
                        {comparison.days.length === 0 ? (
                            <p className="muted">{t('feedsets.compare_empty_days')}</p>
                        ) : (
                            <div className="table-scroll" tabIndex={0} role="group" aria-labelledby="by-day">
                                <table className="feed-table">
                                    <thead>
                                        <tr>
                                            <th scope="col">{t('feedsets.compare_day')}</th>
                                            <th scope="col">{comparison.first.name}</th>
                                            <th scope="col">{comparison.second.name}</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {comparison.days.map((row) => (
                                            <tr key={row.day}>
                                                <th scope="row">
                                                    <time dateTime={row.day}>{row.day}</time>
                                                </th>
                                                <td>{row.first}</td>
                                                <td>{row.second}</td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                        )}
                    </section>
                </>
            )}
            <Link href="/feed/sets" className={buttonClass('secondary')}>
                <AppIcon name="back" />
                {t('feedsets.title')}
            </Link>
        </>
    );
}

FeedSetCompare.layout = inApp((_, t) => ({ title: t('feedsets.compare') }));
