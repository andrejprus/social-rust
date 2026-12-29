import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { CopyLink } from '../../components/CopyLink';
import { PostArticle } from '../../components/posts/PostArticle';
import { postAudienceIcons, type PostAudience, type PostView } from '../../components/posts/types';
import { UndoPublication } from '../../components/posts/UndoPublication';
import { buttonClass } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function Show({
    post,
    own,
    shared,
    undoUntil,
    audience,
}: {
    post: PostView;
    own: boolean;
    shared: boolean;
    undoUntil: string | null;
    audience: PostAudience | null;
}) {
    const t = useT();
    const { user } = usePage().props;
    const title = t('posts.by', { name: post.author.name });
    const content = (
        <>
            {shared && (
                <p className="muted label-icon">
                    <AppIcon name="key" />
                    {t('posts.opened_by_link')}
                </p>
            )}
            <PostArticle post={post} />
            {own && (
                <section className="card-body form-stack" aria-label={t('posts.your_post')}>
                    {post.stage === 'draft' && <p className="muted">{t('posts.is_draft')}</p>}
                    {audience && (
                        <p className="label-icon">
                            <AppIcon name={postAudienceIcons[audience] ?? 'unknown'} />
                            {t('posts.read_by', { audience: t(`post_audience.${audience}`) })}
                        </p>
                    )}
                    {undoUntil && <UndoPublication post={post.id} until={undoUntil} />}
                    <div className="flex flex-wrap gap-2">
                        {post.stage === 'draft' && (
                            <Link href={`/posts/${post.id}/edit`} className={buttonClass()}>
                                <AppIcon name="edit" />
                                {t('posts.resume')}
                            </Link>
                        )}
                        <Link href={`/posts/${post.id}/audience`} className={buttonClass('secondary')}>
                            <AppIcon name="lock" />
                            {t('posts.audience')}
                        </Link>
                        <Link href="/posts" className={buttonClass('secondary')}>
                            <AppIcon name="posts" />
                            {t('posts.yours')}
                        </Link>
                    </div>
                    {post.stage === 'published' && <CopyLink path={`/posts/${post.id}`} />}
                </section>
            )}
        </>
    );

    return user ? (
        <AppLayout title={title}>{content}</AppLayout>
    ) : (
        <GuestLayout title={title} variant="document">
            {content}
        </GuestLayout>
    );
}
