import { router, useForm } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { AppIcon, type IconName } from '../AppIcon';
import { Switch } from '../Choice';
import { FormCard } from '../Form';
import { Skeleton } from '../Loading';
import { Select } from '../Select';
import { ErrorState } from '../States';
import { Button } from '../ui';

export interface Ranking {
    favourites: number;
    longTexts: number;
    externalLinks: number;
    oldDecay: number;
    authorGap: number;
    topicCap: number;
    newAuthors: boolean;
    rareSources: boolean;
}

export interface Priorities {
    saved: Ranking;
    previous: Ranking | null;
    alternative: Ranking | null;
}

interface Sample {
    id: string;
    author: string;
    excerpt: string;
    byTime: number;
}

type Tried =
    | { state: 'loading' | 'failed'; compare: boolean }
    | { state: 'done'; compare: boolean; first: Sample[]; second?: Sample[] }
    | null;

const data = (ranking: Ranking) => ({
    favourites: ranking.favourites,
    long_texts: ranking.longTexts,
    external_links: ranking.externalLinks,
    old_decay: ranking.oldDecay,
    author_gap: ranking.authorGap,
    topic_cap: ranking.topicCap,
    new_authors: ranking.newAuthors,
    rare_sources: ranking.rareSources,
});

const levelled: { name: 'favourites' | 'long_texts' | 'external_links' | 'old_decay'; icon: IconName }[] = [
    { name: 'favourites', icon: 'star' },
    { name: 'long_texts', icon: 'posts' },
    { name: 'external_links', icon: 'link' },
    { name: 'old_decay', icon: 'history' },
];

/** The priorities of the reader's own order, with a look at what they do before saving. */
export function FeedTune({
    priorities,
    levels,
    gaps,
    topicCaps,
    applies,
}: {
    priorities: Priorities;
    levels: number[];
    gaps: number[];
    topicCaps: number[];
    /** The order chosen uses these; the newest first does not. */
    applies: boolean;
}) {
    const t = useT();
    const form = useForm(data(priorities.saved));
    const action = useAction<'undo' | 'reset' | 'alternative'>();
    const [tried, setTried] = useState<Tried>(null);
    const quiet = { preserveScroll: true, preserveState: true };
    // Only the answer to the latest request is shown.
    const asked = useRef(0);
    // After a change made elsewhere on this screen the form shows what is saved now.
    const reread = { preserveScroll: true, preserveState: false };

    const look = (compare: boolean, weights = form.data) => {
        const mine = ++asked.current;
        setTried({ state: 'loading', compare });
        const url = compare ? '/settings/feed/weights/compare' : '/settings/feed/weights/preview';
        sendJson<{ first: Sample[]; second?: Sample[] }>('POST', url, compare ? {} : weights)
            .then(({ status, data: answer }) => {
                if (mine !== asked.current) return;
                if (status !== 200 || !answer) return setTried({ state: 'failed', compare });
                setTried({ state: 'done', compare, ...answer });
            })
            .catch(() => {
                if (mine === asked.current) setTried({ state: 'failed', compare });
            });
    };
    // Samples on show follow every change of the weights.
    const set = <Name extends keyof ReturnType<typeof data>>(name: Name, value: ReturnType<typeof data>[Name]) => {
        const next = { ...form.data, [name]: value };
        form.setData(next);
        if (tried && !tried.compare) look(false, next);
    };
    const choice = (
        name: keyof ReturnType<typeof data>,
        label: Key,
        icon: IconName,
        values: number[],
        named: string,
    ) => (
        <Select
            label={t(label)}
            name={name}
            icon={icon}
            value={String(form.data[name])}
            options={values.map((value) => ({
                value: String(value),
                label: t(`${named}_${value}` as Key),
                icon,
            }))}
            onChange={(value) => set(name, Number(value))}
            error={form.errors[name]}
        />
    );

    return (
        <FormCard
            title={t('feed.tune')}
            icon="filter"
            intro={<p className="muted">{t(applies ? 'feed.tune_intro' : 'feed.tune_idle')}</p>}
            onSubmit={() => form.put('/settings/feed/weights', quiet)}
        >
            {levelled.map(({ name, icon }) => (
                <div key={name}>{choice(name, `feed.weight_${name}`, icon, levels, `feed.level`)}</div>
            ))}
            {choice('author_gap', 'feed.weight_author_gap', 'user', gaps, 'feed.gap')}
            {choice('topic_cap', 'feed.weight_topic_cap', 'list', topicCaps, 'feed.cap')}
            <Switch
                label={t('feed.weight_new_authors')}
                icon="user-plus"
                name="new_authors"
                checked={form.data.new_authors}
                onChange={(event) => set('new_authors', event.target.checked)}
            />
            <Switch
                label={t('feed.weight_rare_sources')}
                icon="rss"
                name="rare_sources"
                checked={form.data.rare_sources}
                onChange={(event) => set('rare_sources', event.target.checked)}
            />
            <div className="flex flex-wrap gap-2">
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="play"
                    busy={tried?.state === 'loading' && !tried.compare}
                    onClick={() => look(false)}
                >
                    {t('feed.tune_preview')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="saved"
                    busy={action.running === 'alternative'}
                    onClick={() =>
                        router.put('/settings/feed/weights/alternative', form.data, action.track('alternative', quiet))
                    }
                >
                    {t('feed.tune_keep')}
                </Button>
                {priorities.alternative && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="compare"
                        busy={tried?.state === 'loading' && tried.compare}
                        onClick={() => look(true)}
                    >
                        {t('feed.tune_compare')}
                    </Button>
                )}
                {priorities.previous && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="undo"
                        busy={action.running === 'undo'}
                        onClick={() => router.post('/settings/feed/weights/undo', {}, action.track('undo', reread))}
                    >
                        {t('feed.tune_undo')}
                    </Button>
                )}
                <Button
                    type="button"
                    variant="secondary"
                    icon="refresh"
                    busy={action.running === 'reset'}
                    onClick={() => router.post('/settings/feed/weights/reset', {}, action.track('reset', reread))}
                >
                    {t('feed.tune_reset')}
                </Button>
            </div>
            {tried?.state === 'loading' && <Skeleton shape="list" />}
            {tried?.state === 'failed' && (
                <ErrorState text={t('feed.tune_failed')} onRetry={() => look(tried.compare)} />
            )}
            {tried?.state === 'done' && (
                <div className="grid gap-4 md:grid-cols-2" role="status">
                    <Samples
                        title={t(tried.compare ? 'feed.tune_saved' : 'feed.tune_proposed')}
                        samples={tried.first}
                    />
                    {tried.second && <Samples title={t('feed.tune_second')} samples={tried.second} />}
                </div>
            )}
        </FormCard>
    );
}

function Samples({ title, samples }: { title: string; samples: Sample[] }) {
    const t = useT();

    return (
        <section className="form-stack min-w-0">
            <p className="label label-icon">
                <AppIcon name="list-numbers" />
                {title}
            </p>
            {samples.length === 0 && <p className="muted">{t('feed.preview_empty')}</p>}
            <ol className="form-stack">
                {samples.map((sample, index) => (
                    <li key={sample.id}>
                        <p className="font-semibold break-words">
                            {t('feed.rule_number', { number: index + 1, name: sample.author })}
                        </p>
                        <p className="break-words">{sample.excerpt}</p>
                        <p className="muted">{t('feed.tune_by_time', { position: sample.byTime })}</p>
                    </li>
                ))}
            </ol>
        </section>
    );
}
