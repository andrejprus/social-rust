import { Link } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { PostArticle } from '../posts/PostArticle';
import type { PostView } from '../posts/types';
import { buttonClass } from '../ui';
import type { FeedItem } from './types';

/** One post of a feed, with what marks it out and the way to open it. */
export function FeedCard({ item }: { item: FeedItem }) {
    const t = useT();

    return (
        <div data-post={item.id} className={item.unread ? 'feed-item-unread space-y-1' : 'space-y-1'}>
            {(item.unread || item.fave) && (
                <p className="chips px-1">
                    {item.unread && (
                        <span className="status status-warn">
                            <AppIcon name="pending" />
                            {t('feed.unread')}
                        </span>
                    )}
                    {item.fave && (
                        <span className="status status-quiet">
                            <AppIcon name="star" />
                            {t('feed.favourite')}
                        </span>
                    )}
                </p>
            )}
            <Card post={item.post} />
        </div>
    );
}

/** A post as a list shows it: polls and mentions are answered on its own page. */
export function Card({ post }: { post: PostView }) {
    const t = useT();

    return (
        <div className="card-body form-stack">
            <PostArticle post={post} level={2} voting={false} />
            <Link
                href={`/posts/${post.id}`}
                className={buttonClass('secondary')}
                aria-label={t('feed.open_post', { name: post.author.name })}
            >
                <AppIcon name="reveal" />
                {t('posts.open')}
            </Link>
        </div>
    );
}
