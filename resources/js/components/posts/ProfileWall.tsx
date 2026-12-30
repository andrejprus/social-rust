import { Link } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Viewed } from '../insights/Viewed';
import { Pager } from '../Pager';
import { buttonClass } from '../ui';
import { PostArticle } from './PostArticle';
import type { PostView } from './types';

export interface Wall {
    items: { post: PostView; pinned: boolean }[];
    total: number;
    previous: string | null;
    next: string | null;
}

/** The published posts under a profile: pinned ones first, then by date. */
export function ProfileWall({ wall }: { wall: Wall }) {
    const t = useT();

    return (
        <section className="form-stack" aria-labelledby="wall">
            <h2 id="wall" className="title-card label-icon">
                <AppIcon name="posts" />
                {t('posts.wall', { count: wall.total })}
            </h2>
            {wall.total === 0 && <p className="muted">{t('posts.wall_empty')}</p>}
            {wall.items.map(({ post, pinned }) => (
                <div key={post.id} className="space-y-1">
                    {pinned && (
                        <p className="muted label-icon">
                            <AppIcon name="pin" />
                            {t('posts.pinned')}
                        </p>
                    )}
                    <Viewed post={post.id} source="wall">
                        <PostArticle post={post} level={3} linked={false} />
                    </Viewed>
                    <Link href={`/posts/${post.id}`} className={buttonClass('secondary')}>
                        <AppIcon name="reveal" />
                        {t('posts.open')}
                    </Link>
                </div>
            ))}
            <Pager label={t('posts.pages')} previous={wall.previous} next={wall.next} />
        </section>
    );
}
