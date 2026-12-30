import { Link, WhenVisible } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { DeferredBlock } from '../../components/DeferredBlock';
import { DayColumns, Figure, Figures, Numbers } from '../../components/insights/Figures';
import { InsightsShell } from '../../components/insights/Shell';
import type { InsightsProps } from '../../components/insights/types';
import { Skeleton } from '../../components/Loading';
import { inApp } from '../../layouts/frames';
import type { Source } from '../../lib/insights';
import { useT, type Key } from '../../lib/i18n';

interface Totals {
    impressions: number;
    repeats: number;
    opens: number;
    readers: number | null;
    guests: number;
}

interface Overview {
    from: string;
    to: string;
    partial: boolean;
    publications: number;
    totals: Totals;
    previous: Totals | null;
    summed: number | null;
}

interface Details {
    daily: { day: string; impressions: number; readers: number | null; partial: boolean; revised: number }[];
    sources: { source: Source; impressions: number | null; readers: number | null; opens: number | null }[];
    groups: { key: string; readers: number | null }[][];
    publications: {
        id: string;
        excerpt: string;
        day: string | null;
        readers: number | null;
        impressions: number;
        repeats: number;
    }[];
}

interface Repeats {
    frequency: number | null;
    distribution: { key: string; readers: number | null }[];
    reopenMinutes: number | null;
    afterEdit: number | null;
    edited: number;
    pins: { id: string; excerpt: string; day: string; before: number; after: number }[];
}

interface Props extends InsightsProps {
    overview: Overview;
    details?: Details;
    repeats?: Repeats;
}

function Method({ minimum }: { minimum: number }) {
    const t = useT();

    return (
        <section className="card-body form-stack" aria-labelledby="method">
            <h2 id="method" className="title-card label-icon">
                <AppIcon name="about" />
                {t('insights.method')}
            </h2>
            <p>{t('insights.method_reader')}</p>
            <p>{t('insights.method_view')}</p>
            <p>{t('insights.method_days')}</p>
            <p>{t('insights.method_small', { count: minimum })}</p>
            <h3 className="font-semibold">{t('insights.incomplete')}</h3>
            <ul className="form-stack">
                {(['private', 'embed', 'guests', 'scripts', 'reposts'] as const).map((key) => (
                    <li key={key} className="muted">
                        {t(`insights.incomplete_${key}`)}
                    </li>
                ))}
            </ul>
        </section>
    );
}

function Head({ overview }: { overview: Overview }) {
    const t = useT();
    const { totals, previous } = overview;
    const shown = (value: number | null) => value ?? t('insights.hidden');
    const before = (value: number | null | undefined) =>
        previous && value !== null && value !== undefined ? t('insights.before', { value }) : undefined;

    return (
        <>
            <p className="muted">
                {t(overview.partial ? 'insights.span_partial' : 'insights.span', {
                    from: overview.from,
                    to: overview.to,
                })}
            </p>
            <Figures>
                <Figure label={t('insights.readers')} value={shown(totals.readers)} note={before(previous?.readers)} />
                <Figure
                    label={t('insights.impressions')}
                    value={totals.impressions}
                    note={before(previous?.impressions)}
                />
                <Figure label={t('insights.repeats')} value={totals.repeats} note={before(previous?.repeats)} />
                <Figure label={t('insights.opens')} value={totals.opens} note={before(previous?.opens)} />
                <Figure label={t('insights.guests')} value={totals.guests} note={before(previous?.guests)} />
            </Figures>
            {totals.readers !== null && overview.summed !== null && overview.publications > 1 && (
                <p>
                    {t('insights.combined', {
                        count: overview.publications,
                        readers: totals.readers,
                        summed: overview.summed,
                    })}
                </p>
            )}
        </>
    );
}

function Body({ details, opens }: { details: Details; opens: number }) {
    const t = useT();
    const shown = (value: number | null) => value ?? t('insights.hidden');
    const wall = details.sources.find((row) => row.source === 'wall')?.opens;
    const revised = details.daily.filter((day) => day.revised !== 0);

    return (
        <>
            <section className="card-body form-stack" aria-labelledby="daily">
                <h2 id="daily" className="title-card label-icon">
                    <AppIcon name="calendar" />
                    {t('insights.by_day')}
                </h2>
                {(['impressions', 'readers'] as const).map((measure) => (
                    <DayColumns
                        key={measure}
                        title={t(`insights.${measure}`)}
                        head={[t('insights.day'), t(`insights.${measure}`)]}
                        days={details.daily.map((day) => ({
                            day: day.day,
                            value: day[measure],
                            partial: day.partial,
                        }))}
                    />
                ))}
                {revised.map((day) => (
                    <p key={day.day} className="muted">
                        {t('insights.revised', { day: day.day, change: day.revised })}
                    </p>
                ))}
            </section>
            <section className="card-body form-stack" aria-labelledby="path">
                <h2 id="path" className="title-card label-icon">
                    <AppIcon name="rss" />
                    {t('insights.path')}
                </h2>
                {details.sources.length === 0 ? (
                    <p className="muted">{t('insights.empty')}</p>
                ) : (
                    <>
                        <Numbers
                            caption={t('insights.path_caption')}
                            head={[
                                t('insights.source'),
                                t('insights.impressions'),
                                t('insights.readers'),
                                t('insights.opens'),
                            ]}
                            rows={details.sources.map((row) => [
                                t(`insights.source_${row.source}` as Key),
                                shown(row.impressions),
                                shown(row.readers),
                                shown(row.opens),
                            ])}
                        />
                        {wall != null && opens > 0 && (
                            <p>{t('insights.wall_share', { percent: Math.round((wall * 100) / opens) })}</p>
                        )}
                    </>
                )}
            </section>
            {details.groups.length > 0 && (
                <section className="card-body form-stack" aria-labelledby="audience">
                    <h2 id="audience" className="title-card label-icon">
                        <AppIcon name="friends" />
                        {t('insights.audience')}
                    </h2>
                    {details.groups.map((group) => (
                        <Numbers
                            key={group[0].key}
                            caption={t(`insights.group_${group[0].key}` as Key)}
                            head={[t('insights.kind'), t('insights.readers')]}
                            rows={group.map((part) => [t(`insights.segment_${part.key}` as Key), shown(part.readers)])}
                        />
                    ))}
                </section>
            )}
            <section className="card-body form-stack" aria-labelledby="publications">
                <h2 id="publications" className="title-card label-icon">
                    <AppIcon name="articles" />
                    {t('insights.publications')}
                </h2>
                {details.publications.length === 0 ? (
                    <p className="muted">{t('insights.no_publications')}</p>
                ) : (
                    <Numbers
                        caption={t('insights.publications_caption')}
                        head={[
                            t('insights.publication'),
                            t('insights.readers'),
                            t('insights.impressions'),
                            t('insights.repeats'),
                        ]}
                        rows={details.publications.map((post) => [
                            <Link href={`/posts/${post.id}`} className="link">
                                {post.excerpt || t('insights.untitled')}
                            </Link>,
                            shown(post.readers),
                            post.impressions,
                            post.repeats,
                        ])}
                    />
                )}
            </section>
        </>
    );
}

function Again({ repeats }: { repeats: Repeats }) {
    const t = useT();
    const shown = (value: number | null) => value ?? t('insights.hidden');

    return (
        <section className="card-body form-stack" aria-labelledby="again">
            <h2 id="again" className="title-card label-icon">
                <AppIcon name="refresh" />
                {t('insights.again')}
            </h2>
            <Figures>
                <Figure
                    label={t('insights.frequency')}
                    value={repeats.frequency === null ? t('insights.hidden') : (repeats.frequency / 10).toFixed(1)}
                />
                <Figure
                    label={t('insights.reopen')}
                    value={
                        repeats.reopenMinutes === null
                            ? t('insights.hidden')
                            : t('insights.minutes', { count: repeats.reopenMinutes })
                    }
                />
                {repeats.edited > 0 && <Figure label={t('insights.after_edit')} value={shown(repeats.afterEdit)} />}
            </Figures>
            {repeats.distribution.length > 0 && (
                <Numbers
                    caption={t('insights.distribution')}
                    head={[t('insights.kind'), t('insights.readers')]}
                    rows={repeats.distribution.map((part) => [
                        t(`insights.times_${part.key}` as Key),
                        shown(part.readers),
                    ])}
                />
            )}
            {repeats.pins.length > 0 && (
                <Numbers
                    caption={t('insights.pins')}
                    head={[t('insights.publication'), t('insights.pin_before'), t('insights.pin_after')]}
                    rows={repeats.pins.map((pin) => [
                        `${pin.excerpt || t('insights.untitled')} (${pin.day})`,
                        (pin.before / 10).toFixed(1),
                        (pin.after / 10).toFixed(1),
                    ])}
                />
            )}
        </section>
    );
}

export default function Reach({ overview, details, repeats, ...shared }: Props) {
    const t = useT();

    return (
        <InsightsShell {...shared}>
            <Head overview={overview} />
            {overview.publications === 0 ? (
                <p className="card-body muted">{t('insights.no_publications')}</p>
            ) : (
                <>
                    <DeferredBlock name="details">
                        {() => <Body details={details!} opens={overview.totals.opens} />}
                    </DeferredBlock>
                    <WhenVisible
                        key={JSON.stringify(shared.filters)}
                        data="repeats"
                        fallback={<Skeleton shape="list" />}
                    >
                        {repeats ? <Again repeats={repeats} /> : <Skeleton shape="list" />}
                    </WhenVisible>
                </>
            )}
            <Method minimum={shared.minimum} />
        </InsightsShell>
    );
}

Reach.layout = inApp((_, t) => ({ title: t('insights.screen_reach') }));
