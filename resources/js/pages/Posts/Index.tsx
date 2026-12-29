import { Link, router } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { postAudienceIcons, postAudiences, type PostAudience } from '../../components/posts/types';
import { buttonClass, EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import AppLayout from '../../layouts/AppLayout';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';

export interface PostRow {
    id: string;
    excerpt: string;
    stage: 'draft' | 'published';
    format: 'text' | 'image' | 'mixed';
    audience: PostAudience;
    publishedAt: string | null;
    updatedAt: string;
}

export default function PostsIndex({
    posts,
    total,
    filters,
}: {
    posts: { items: PostRow[]; total: number; previous: string | null; next: string | null };
    total: number;
    filters: { audience: string; format: string; stage: string; from: string; to: string };
}) {
    const t = useT();
    const action = useAction<'list'>();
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
            ],
        },
        {
            name: 'stage',
            label: t('posts.filter_stage'),
            icon: 'pending',
            options: [
                any,
                { value: 'draft', label: t('posts.stage_draft'), icon: 'edit' },
                { value: 'published', label: t('posts.stage_published'), icon: 'done' },
            ],
        },
        { name: 'from', label: t('posts.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('posts.filter_to'), icon: 'calendar', date: true },
    ];
    const apply = (values: FilterValues) =>
        router.get('/posts', filled(values), action.track('list', { preserveScroll: true, preserveState: true }));

    return (
        <AppLayout title={t('posts.yours')}>
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h1 className="title-page">{t('posts.yours')}</h1>
                <Link href="/posts/create?from=/posts" className={buttonClass()}>
                    <AppIcon name="create" />
                    {t('nav.create_post')}
                </Link>
            </div>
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
            ) : posts.items.length === 0 ? (
                <p className="muted">{t('filter.none')}</p>
            ) : (
                <ul className="form-stack">
                    {posts.items.map((post) => (
                        <li key={post.id} className="card-body form-stack">
                            <h2 className="font-semibold break-words">{post.excerpt || t('posts.no_words')}</h2>
                            <ul className="chips">
                                <li className="status status-quiet">
                                    <AppIcon name={post.stage === 'draft' ? 'edit' : 'done'} />
                                    {t(`posts.stage_${post.stage}`)}
                                </li>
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
                            <div className="flex flex-wrap gap-2">
                                <Link
                                    href={post.stage === 'draft' ? `/posts/${post.id}/edit` : `/posts/${post.id}`}
                                    className={buttonClass('secondary')}
                                >
                                    <AppIcon name={post.stage === 'draft' ? 'edit' : 'reveal'} />
                                    {t(post.stage === 'draft' ? 'posts.resume' : 'posts.open')}
                                </Link>
                                <Link href={`/posts/${post.id}/audience`} className={buttonClass('secondary')}>
                                    <AppIcon name="lock" />
                                    {t('posts.audience')}
                                </Link>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
            <Pager label={t('posts.pages')} previous={posts.previous} next={posts.next} />
        </AppLayout>
    );
}
