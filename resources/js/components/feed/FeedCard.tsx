import { Link } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { AppIcon } from '../AppIcon';
import { Menu } from '../Menu';
import { PostArticle } from '../posts/PostArticle';
import type { PostView } from '../posts/types';
import { Button, buttonClass } from '../ui';
import type { FeedItem } from './types';

/** What the reader can say about how far they have read, on one card. */
export interface Marking {
    mark: (id: string, read: boolean) => void;
    until: (id: string) => void;
    /** The post whose mark is being saved. */
    busy: string | null;
}

/** One post of a feed, with what marks it out and the way to open it. */
export function FeedCard({
    item,
    post = item.post,
    unread = item.unread,
    updated,
    marking,
    onExplain,
}: {
    item: FeedItem;
    /** The post as it is now, where it changed since the list was loaded. */
    post?: PostView;
    unread?: boolean;
    /** Shows the corrected words, where some are waiting. */
    updated?: () => void;
    marking?: Marking;
    /** Asks why the post stands where it does. */
    onExplain?: () => void;
}) {
    const t = useT();

    // The wrapper takes the focus by the J and K keys and when a neighbour is taken off.
    return (
        <div data-post={item.id} tabIndex={-1} className={unread ? 'feed-item feed-item-unread' : 'feed-item'}>
            <div className="flex items-center gap-2 px-1">
                <p className="chips flex-1">
                    {unread && (
                        <span className="status status-warn">
                            <AppIcon name="pending" />
                            {t(item.seen ? 'feed.not_read' : 'feed.unread')}
                        </span>
                    )}
                    {item.outside && (
                        <span className="status status-quiet">
                            <AppIcon name="friends" />
                            {t('feed.outside')}
                        </span>
                    )}
                    {item.fave && (
                        <span className="status status-quiet">
                            <AppIcon name="star" />
                            {t('feed.favourite')}
                        </span>
                    )}
                </p>
                {marking && (
                    <Menu
                        label={t('feed.marks', { name: post.author.name })}
                        icon="expand"
                        busy={marking.busy === item.id}
                        trigger={<AppIcon name="done" />}
                        triggerClass="control-button"
                        items={[
                            unread
                                ? {
                                      label: t('feed.mark_read'),
                                      icon: 'done',
                                      onSelect: () => marking.mark(item.id, true),
                                  }
                                : {
                                      label: t('feed.mark_unread'),
                                      icon: 'pending',
                                      onSelect: () => marking.mark(item.id, false),
                                  },
                            { label: t('feed.mark_until'), icon: 'list-check', onSelect: () => marking.until(item.id) },
                            ...(onExplain
                                ? [{ label: t('feed.why'), icon: 'about' as const, onSelect: onExplain }]
                                : []),
                        ]}
                    />
                )}
            </div>
            {updated && (
                <p className="card-body flex flex-wrap items-center justify-between gap-2" role="status">
                    <span className="label-icon">
                        <AppIcon name="edit" />
                        {t('feed.updated')}
                    </span>
                    <Button type="button" variant="secondary" icon="refresh" onClick={updated}>
                        {t('feed.show_update')}
                    </Button>
                </p>
            )}
            <Card
                post={post}
                onOpen={() => void sendJson('PUT', '/feed/reads', { read: [item.id] }, true).catch(() => {})}
            />
        </div>
    );
}

/** The place of a post that is not to be shown any more, as tall as it was. */
export function GoneCard({ height }: { height: number }) {
    const t = useT();

    return (
        <div className="feed-gone">
            <svg width="100%" height={height} aria-hidden="true" />
            <p className="muted label-icon" role="status">
                <AppIcon name="hide" />
                {t('feed.gone')}
            </p>
        </div>
    );
}

/** A post as a list shows it: polls and mentions are answered on its own page. */
export function Card({ post, onOpen }: { post: PostView; onOpen?: () => void }) {
    const t = useT();

    return (
        <PostArticle post={post} level={2} voting={false}>
            <Link
                href={`/posts/${post.id}`}
                className={buttonClass('secondary')}
                aria-label={t('feed.open_post', { name: post.author.name })}
                onClick={onOpen}
            >
                <AppIcon name="reveal" />
                {t('posts.open')}
            </Link>
        </PostArticle>
    );
}
