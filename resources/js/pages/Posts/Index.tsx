import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { filled, LiveCount } from '../../components/LiveCount';
import { GrowingList } from '../../components/GrowingList';
import { Skeleton } from '../../components/Loading';
import type { Pin } from '../../components/posts/PostLifeActions';
import { postAudienceIcons, postAudiences, type PostAudience, type PostStage } from '../../components/posts/types';
import { Button, buttonClass, EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { inPosts } from '../../layouts/frames';

export interface PostRow {
    id: string;
    excerpt: string;
    stage: PostStage;
    format: 'text' | 'image' | 'mixed' | 'poll';
    audience: PostAudience;
    publishedAt: string | null;
    updatedAt: string;
    pinned: boolean;
    purgeAfter: string | null;
}

const stageIcons: Record<PostStage, IconName> = {
    draft: 'edit',
    shelved: 'saved',
    scheduled: 'calendar',
    published: 'done',
    archived: 'saved',
    trashed: 'delete',
};

const editable = (stage: PostStage) => stage === 'draft' || stage === 'shelved';

/** What a change on this screen can alter; the rest of the page stays as it is. */
const CHANGED = ['posts', 'filters', 'total', 'pins', 'status', 'navigation'];
/** The list is read from its start again: the stretches it has grown by would keep what is gone. */
const AFRESH = { only: CHANGED, reset: ['posts'] };

export default function PostsIndex({
    posts,
    total,
    filters,
    pins = [],
}: {
    pins?: Pin[];
    /** Absent where reading it failed. */
    posts?: { data: PostRow[] };
    total: number;
    filters: { audience: string; format: string; stage: string; from: string; to: string };
}) {
    const t = useT();
    const action = useAction<'list' | `up:${string}` | `down:${string}` | `unpin:${string}` | 'restore' | 'purge'>();
    const { errors } = usePage().props;
    const [restoring, setRestoring] = useState<string | null>(null);
    const [purging, setPurging] = useState<string | null>(null);
    const refreshing = useLatched(action.running === 'list');
    const any = { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const };

    const fields: FilterField[] = [
        {
            name: 'audience',
            label: t('posts.audience'),
            icon: 'lock',
            options: [
                any,
                ...postAudiences.map((audience) => ({
                    value: audience,
                    label: t(`post_audience.${audience}`),
                    icon: postAudienceIcons[audience],
                })),
            ],
        },
        {
            name: 'format',
            label: t('posts.filter_format'),
            icon: 'photo',
            options: [
                any,
                { value: 'text', label: t('posts.format_text'), icon: 'posts' },
                { value: 'image', label: t('posts.format_image'), icon: 'photo' },
                { value: 'mixed', label: t('posts.format_mixed'), icon: 'album' },
                { value: 'poll', label: t('posts.format_poll'), icon: 'polls' },
                { value: 'link', label: t('posts.format_link'), icon: 'link' },
            ],
        },
        {
            name: 'stage',
            label: t('posts.filter_stage'),
            icon: 'pending',
            options: [
                any,
                ...(Object.keys(stageIcons) as PostStage[]).map((stage) => ({
                    value: stage,
                    label: t(`posts.stage_${stage}`),
                    icon: stageIcons[stage],
                })),
            ],
        },
        { name: 'from', label: t('posts.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('posts.filter_to'), icon: 'calendar', date: true },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/posts',
            filled(values),
            action.track('list', {
                only: ['posts', 'filters', 'status'],
                reset: ['posts'],
                preserveScroll: true,
                preserveState: true,
            }),
        );

    const restore = (id: string, confirmed: boolean) => {
        setRestoring(id);
        router.post(
            `/posts/${id}/restore`,
            { confirm_widening: confirmed },
            action.track('restore', { ...AFRESH, preserveScroll: true, preserveState: true }),
        );
    };

    return (
        <>
            {filters.stage === 'trashed' && <p className="muted">{t('posts.trash_text')}</p>}
            {pins.length > 0 && !filters.stage && (
                <section className="card-body form-stack" aria-labelledby="pins">
                    <h2 id="pins" className="title-card label-icon">
                        <AppIcon name="pin" />
                        {t('posts.pins')}
                    </h2>
                    <ol className="rows">
                        {pins.map((pin, index) => (
                            <li key={pin.id} className="row flex-wrap">
                                <Link href={`/posts/${pin.id}`} className="link min-w-0 flex-1 break-words">
                                    {pin.excerpt || t('posts.no_words')}
                                </Link>
                                {pin.until && (
                                    <span className="muted">
                                        <When text="posts.pinned_until" at={pin.until} time />
                                    </span>
                                )}
                                {(['up', 'down'] as const).map((way) => (
                                    <Button
                                        key={way}
                                        type="button"
                                        variant="secondary"
                                        icon={way === 'up' ? 'move-up' : 'move-down'}
                                        disabled={
                                            action.running !== null ||
                                            (way === 'up' ? index === 0 : index === pins.length - 1)
                                        }
                                        busy={action.running === `${way}:${pin.id}`}
                                        onClick={() =>
                                            router.put(
                                                `/posts/${pin.id}/pin/position`,
                                                { up: way === 'up' },
                                                action.track(`${way}:${pin.id}`, { ...AFRESH, preserveScroll: true }),
                                            )
                                        }
                                    >
                                        {t(way === 'up' ? 'posts.pin_up' : 'posts.pin_down', { number: index + 1 })}
                                    </Button>
                                ))}
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="unpin"
                                    busy={action.running === `unpin:${pin.id}`}
                                    onClick={() =>
                                        router.delete(
                                            `/posts/${pin.id}/pin`,
                                            action.track(`unpin:${pin.id}`, { ...AFRESH, preserveScroll: true }),
                                        )
                                    }
                                >
                                    {t('posts.unpin')}
                                </Button>
                            </li>
                        ))}
                    </ol>
                </section>
            )}
            {total > 0 && (
                <FilterPanel
                    fields={fields}
                    value={filters}
                    status={(values) => <LiveCount url="/posts/count" values={values} total={total} />}
                    busy={action.running === 'list'}
                    onApply={apply}
                />
            )}
            {refreshing ? (
                <Skeleton shape="post" />
            ) : total === 0 ? (
                <EmptyState icon="posts" title={t('posts.none_title')} text={t('posts.none_text')} />
            ) : (
                <GrowingList
                    name="posts"
                    items={posts?.data}
                    shape="post"
                    empty={<p className="muted">{t('filter.none')}</p>}
                >
                    {(rows) => (
                        <ul className="form-stack">
                            {rows.map((post) => (
                                <li key={post.id} className="card-body form-stack">
                                    <h2 className="font-semibold break-words">{post.excerpt || t('posts.no_words')}</h2>
                                    <ul className="chips">
                                        <li className="status status-quiet">
                                            <AppIcon name={stageIcons[post.stage]} />
                                            {t(`posts.stage_${post.stage}`)}
                                        </li>
                                        {post.pinned && (
                                            <li className="status status-quiet">
                                                <AppIcon name="pin" />
                                                {t('posts.pinned')}
                                            </li>
                                        )}
                                        <li className="status status-quiet">
                                            <AppIcon name={postAudienceIcons[post.audience] ?? 'unknown'} />
                                            {t(`post_audience.${post.audience}`)}
                                        </li>
                                        <li className="status status-quiet">
                                            <AppIcon name={post.format === 'text' ? 'posts' : 'photo'} />
                                            {t(`posts.format_${post.format}`)}
                                        </li>
                                    </ul>
                                    <p className="muted">
                                        {post.publishedAt ? (
                                            <When text="posts.published_on" at={post.publishedAt} time />
                                        ) : (
                                            <When text="posts.saved_on" at={post.updatedAt} time />
                                        )}
                                    </p>
                                    {post.purgeAfter && (
                                        <p className="muted">
                                            <When text="posts.purged_on" at={post.purgeAfter} />
                                        </p>
                                    )}
                                    {post.stage === 'trashed' ? (
                                        <div className="flex flex-wrap gap-2">
                                            <Button
                                                type="button"
                                                icon="undo"
                                                disabled={action.running !== null}
                                                onClick={() => restore(post.id, false)}
                                            >
                                                {t('posts.restore_post')}
                                            </Button>
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="delete"
                                                onClick={() => setPurging(post.id)}
                                            >
                                                {t('posts.purge')}
                                            </Button>
                                        </div>
                                    ) : (
                                        <div className="flex flex-wrap gap-2">
                                            <Link
                                                href={
                                                    editable(post.stage)
                                                        ? `/posts/${post.id}/edit`
                                                        : `/posts/${post.id}`
                                                }
                                                className={buttonClass('secondary')}
                                            >
                                                <AppIcon name={editable(post.stage) ? 'edit' : 'reveal'} />
                                                {t(editable(post.stage) ? 'posts.resume' : 'posts.open')}
                                            </Link>
                                            <Link
                                                href={`/posts/${post.id}/audience`}
                                                className={buttonClass('secondary')}
                                            >
                                                <AppIcon name="lock" />
                                                {t('posts.audience')}
                                            </Link>
                                        </div>
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </GrowingList>
            )}
            <ConfirmDialog
                open={restoring !== null && !!errors.confirm_widening}
                title={t('posts.widen_title')}
                text={errors.confirm_widening ?? ''}
                confirmLabel={t('posts.restore_anyway')}
                icon="undo"
                variant="primary"
                busy={action.running === 'restore'}
                onConfirm={() => restore(restoring!, true)}
                onClose={() => setRestoring(null)}
            />
            <ConfirmDialog
                open={purging !== null}
                title={t('posts.purge_title')}
                text={t('posts.purge_text')}
                confirmLabel={t('posts.purge')}
                icon="delete"
                busy={action.running === 'purge'}
                onConfirm={() =>
                    router.delete(
                        `/posts/${purging}/purge`,
                        action.track('purge', {
                            ...AFRESH,
                            preserveScroll: true,
                            onSuccess: () => setPurging(null),
                        }),
                    )
                }
                onClose={() => setPurging(null)}
            />
        </>
    );
}

PostsIndex.layout = inPosts((_, t) => t('posts.yours'), '/posts');
