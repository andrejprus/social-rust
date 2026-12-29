import { Link, usePage, usePoll } from '@inertiajs/react';
import { useEffect } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Discussion } from '../../components/comments/Thread';
import { CopyLink } from '../../components/CopyLink';
import { CoauthorCard, type Signing } from '../../components/posts/CoauthorCard';
import { ExpiryCard, type Ending } from '../../components/posts/ExpiryCard';
import { PostArticle } from '../../components/posts/PostArticle';
import { PostLifeActions, type Pin } from '../../components/posts/PostLifeActions';
import type { Planned } from '../../components/posts/ScheduleDialog';
import { ScheduledActions } from '../../components/posts/ScheduledActions';
import { postAudienceIcons, type PostAudience, type PostView } from '../../components/posts/types';
import { UndoPublication } from '../../components/posts/UndoPublication';
import { buttonClass } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';
import { BACKGROUND } from '../../lib/poll';

const POLL_EVERY = 20_000;

export default function Show({
    post,
    own,
    shared,
    undoUntil,
    audience,
    pinned = false,
    pins = [],
    maxPins = 3,
    version = null,
    schedule = null,
    expiry = null,
    signing = null,
    discussed = false,
}: {
    /** The reader may see the replies under the post. */
    discussed?: boolean;
    expiry?: Ending | null;
    signing?: Signing | null;
    /** Of one's own post, for the changes that name it. */
    version?: number | null;
    schedule?: Planned | null;
    post: PostView;
    own: boolean;
    shared: boolean;
    undoUntil: string | null;
    audience: PostAudience | null;
    pinned?: boolean;
    pins?: Pin[];
    maxPins?: number;
}) {
    const t = useT();
    const { user } = usePage().props;
    const title = t('posts.by', { name: post.author.name });
    // Votes of others and the closing of a poll show up by themselves, while one is running
    // and the tab is looked at.
    const running = post.blocks.some((block) => block.type === 'poll' && block.state && !block.state.closed);
    const { start, stop } = usePoll(
        POLL_EVERY,
        { only: ['post'], headers: BACKGROUND },
        { autoStart: false, background: 'pause', mode: 'rest' },
    );
    useEffect(() => {
        if (!running) return;
        start();

        return stop;
    }, [running, start, stop]);
    const content = (
        <>
            {shared && (
                <p className="muted label-icon">
                    <AppIcon name="key" />
                    {t('posts.opened_by_link')}
                </p>
            )}
            <PostArticle post={post} />
            {signing && <CoauthorCard post={post.id} own={own} signing={signing} />}
            {!own && post.historyPublic && post.editedAt && (
                <Link href={`/posts/${post.id}/history`} className={buttonClass('secondary')}>
                    <AppIcon name="history" />
                    {t('posts.history')}
                </Link>
            )}
            {own && (
                <section className="card-body form-stack" aria-label={t('posts.your_post')}>
                    {post.stage === 'draft' && <p className="muted">{t('posts.is_draft')}</p>}
                    {post.stage === 'shelved' && <p className="muted">{t('posts.is_shelved')}</p>}
                    {post.stage === 'archived' && <p className="muted">{t('posts.is_archived')}</p>}
                    {schedule && version !== null && (
                        <ScheduledActions post={post.id} version={version} planned={schedule} />
                    )}
                    {expiry && <ExpiryCard post={post.id} ending={expiry} />}
                    {pinned && (
                        <p className="label-icon">
                            <AppIcon name="pin" />
                            {t('posts.pinned')}
                        </p>
                    )}
                    {audience && (
                        <p className="label-icon">
                            <AppIcon name={postAudienceIcons[audience] ?? 'unknown'} />
                            {t('posts.read_by', { audience: t(`post_audience.${audience}`) })}
                        </p>
                    )}
                    {undoUntil && <UndoPublication post={post.id} until={undoUntil} />}
                    <div className="flex flex-wrap gap-2">
                        {(post.stage === 'draft' || post.stage === 'shelved') && (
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
                    <PostLifeActions
                        post={post.id}
                        stage={post.stage}
                        pinned={pinned}
                        pins={pins}
                        maxPins={maxPins}
                        historyShown={post.editedAt !== null}
                    />
                    {post.stage === 'published' && <CopyLink path={`/posts/${post.id}`} />}
                </section>
            )}
            {discussed && <Discussion key={post.id} post={post.id} />}
            {!user && !shared && (
                <p className="muted">
                    <Link href="/login" className="link label-icon">
                        <AppIcon name="login" />
                        {t('comments.log_in')}
                    </Link>
                </p>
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
