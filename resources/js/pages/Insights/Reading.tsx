import { WhenVisible } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { DeferredBlock } from '../../components/DeferredBlock';
import { Figure, Figures, Numbers } from '../../components/insights/Figures';
import { InsightsShell } from '../../components/insights/Shell';
import type { InsightsProps } from '../../components/insights/types';
import { Skeleton } from '../../components/Loading';
import { inApp } from '../../layouts/frames';
import { useT, type Key } from '../../lib/i18n';

interface Depth {
    visits: number;
    enough: boolean;
    middle: number | null;
    finished: number | null;
    skimmed: number | null;
    interrupted: number | null;
    afterReturn: number | null;
    expected: number | null;
    lower: number | null;
    median: number | null;
    upper: number | null;
    firstChapter: number | null;
    lengths: { key: string; visits: number; depth: number | null; finished: number | null }[];
}

interface Parts {
    single: boolean;
    stops: { block: number; visits: number | null }[];
    chapters: { title: string; returns: number | null }[];
    linksBefore: number | null;
    linksAfter: number | null;
}

interface Props extends InsightsProps {
    depth?: Depth;
    parts?: Parts;
}

function Summary({ depth, minimum }: { depth: Depth; minimum: number }) {
    const t = useT();
    const share = (value: number | null) => (value === null ? t('insights.hidden') : `${value}%`);
    const seconds = (value: number | null) =>
        value === null ? t('insights.hidden') : t('insights.seconds', { count: value });

    if (!depth.enough) {
        return <p className="card-body muted">{t('insights.too_few_visits', { count: minimum })}</p>;
    }

    return (
        <>
            <section className="form-stack" aria-labelledby="depth">
                <h2 id="depth" className="title-card label-icon">
                    <AppIcon name="articles" />
                    {t('insights.depth')}
                </h2>
                <Figures>
                    <Figure label={t('insights.visits')} value={depth.visits} />
                    <Figure label={t('insights.middle')} value={share(depth.middle)} />
                    <Figure label={t('insights.finished')} value={share(depth.finished)} />
                    <Figure label={t('insights.skimmed')} value={share(depth.skimmed)} />
                </Figures>
            </section>
            <section className="form-stack" aria-labelledby="pace">
                <h2 id="pace" className="title-card label-icon">
                    <AppIcon name="clock" />
                    {t('insights.pace')}
                </h2>
                <Figures>
                    <Figure label={t('insights.expected')} value={seconds(depth.expected)} />
                    <Figure
                        label={t('insights.median')}
                        value={seconds(depth.median)}
                        note={
                            depth.lower !== null && depth.upper !== null
                                ? t('insights.spread', { from: depth.lower, to: depth.upper })
                                : undefined
                        }
                    />
                    <Figure label={t('insights.first_chapter')} value={seconds(depth.firstChapter)} />
                    <Figure label={t('insights.interrupted')} value={share(depth.interrupted)} />
                    <Figure label={t('insights.after_return')} value={depth.afterReturn ?? t('insights.hidden')} />
                </Figures>
            </section>
            {depth.lengths.length > 0 && (
                <section className="card-body">
                    <Numbers
                        caption={t('insights.lengths')}
                        head={[
                            t('insights.length'),
                            t('insights.visits'),
                            t('insights.average_depth'),
                            t('insights.finished'),
                        ]}
                        rows={depth.lengths.map((length) => [
                            t(`insights.length_${length.key}` as Key),
                            length.visits || t('insights.hidden'),
                            share(length.depth),
                            share(length.finished),
                        ])}
                    />
                </section>
            )}
        </>
    );
}

function Inside({ parts }: { parts: Parts }) {
    const t = useT();
    const shown = (value: number | null) => value ?? t('insights.hidden');

    return (
        <section className="card-body form-stack" aria-labelledby="inside">
            <h2 id="inside" className="title-card label-icon">
                <AppIcon name="list" />
                {t('insights.inside')}
            </h2>
            <Numbers
                caption={t('insights.links')}
                head={[t('insights.kind'), t('insights.presses')]}
                rows={[
                    [t('insights.links_before'), shown(parts.linksBefore)],
                    [t('insights.links_after'), shown(parts.linksAfter)],
                ]}
            />
            {!parts.single && <p className="muted">{t('insights.choose_publication')}</p>}
            {parts.stops.length > 0 && (
                <Numbers
                    caption={t('insights.stops')}
                    head={[t('insights.block'), t('insights.visits')]}
                    rows={parts.stops.map((stop) => [
                        t('insights.block_number', { number: stop.block }),
                        shown(stop.visits),
                    ])}
                />
            )}
            {parts.chapters.length > 0 && (
                <Numbers
                    caption={t('insights.chapters')}
                    head={[t('insights.chapter'), t('insights.returns')]}
                    rows={parts.chapters.map((chapter) => [chapter.title, shown(chapter.returns)])}
                />
            )}
        </section>
    );
}

export default function Reading({ depth, parts, ...shared }: Props) {
    const t = useT();

    return (
        <InsightsShell {...shared}>
            <DeferredBlock name="depth">{() => <Summary depth={depth!} minimum={shared.minimum} />}</DeferredBlock>
            <WhenVisible key={JSON.stringify(shared.filters)} data="parts" fallback={<Skeleton shape="list" />}>
                {parts ? <Inside parts={parts} /> : <Skeleton shape="list" />}
            </WhenVisible>
            <section className="card-body form-stack" aria-labelledby="method">
                <h2 id="method" className="title-card label-icon">
                    <AppIcon name="about" />
                    {t('insights.method')}
                </h2>
                <p>{t('insights.method_time')}</p>
                <p>{t('insights.method_finished')}</p>
                <p>{t('insights.method_small', { count: shared.minimum })}</p>
            </section>
        </InsightsShell>
    );
}

Reading.layout = inApp((_, t) => ({ title: t('insights.screen_reading') }));
