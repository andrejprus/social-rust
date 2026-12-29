import { Link, useRemember } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { ForbiddenState } from '../States';
import { Avatar, Button, buttonClass } from '../ui';
import type { PostView } from '../posts/types';
import { Card, GoneCard } from './FeedCard';
import { FeedList } from './FeedList';
import { useKeptPlace } from './scroll';
import { useFeedSync } from './sync';
import type { FeedFilters, FeedPosts, FeedTab, FeedWindow } from './types';

/**
 * One reading of a feed, kept current: the post a link pointed at, what came in since, and the
 * list or the word on why there is none.
 */
export function FeedBody({
    tab,
    filters,
    window: slice,
    posts,
    linked,
    zone,
    days,
    keys,
    silent,
    sessionLimit,
    onNewest,
    onTabs,
    empty,
}: {
    tab: FeedTab;
    filters: FeedFilters;
    window: FeedWindow;
    posts: FeedPosts;
    linked: { post: PostView | null } | null;
    zone: string;
    days: boolean;
    keys: boolean;
    silent: boolean;
    sessionLimit: number;
    onNewest: () => void;
    onTabs: (tabs: FeedTab[]) => void;
    /** What to show where there is no post. */
    empty: ReactNode;
}) {
    const t = useT();
    const root = useRef<HTMLDivElement>(null);
    const cards = useRef<HTMLDivElement>(null);
    const sync = useFeedSync({ tab, filters, window: slice, items: posts.data, root: cards, onTabs });
    const kept = useKeptPlace(root, sync.revealed.map((item) => item.id).join(' '));
    const { count, authors } = sync.fresh;
    // A list that does not start at the newest cannot have new posts slipped in above it. Only
    // the pages that can tell say how much is above, so what was said last is kept.
    const [above, setAbove] = useRemember(posts.above ?? 0, `feed-above:${slice.key}`);
    useEffect(() => {
        if (posts.above !== undefined) setAbove(posts.above);
    }, [posts.above, setAbove]);
    const reveal = () => {
        if (above > 0 || posts.data.length === 0) return onNewest();
        kept();
        void sync.check(true).then((delta) => {
            // Too many to slip in: the feed is read again from the top.
            if (delta && !delta.items && delta.fresh.count > 0) onNewest();
        });
    };

    return (
        <div ref={cards} className="form-stack">
            {/* Said to a screen reader without moving the focus. */}
            <div role="status" className="feed-new">
                {count > 0 && (
                    <Button type="button" icon="move-up" onClick={reveal}>
                        {t('feed.new_posts', { count })}
                        <span className="flex" aria-hidden="true">
                            {authors.map((author) => (
                                <Avatar key={author.id} user={author} className="avatar-small" />
                            ))}
                        </span>
                        <span className="sr-only">
                            {t('feed.new_from', { names: authors.map((author) => author.name).join(', ') })}
                        </span>
                    </Button>
                )}
            </div>
            {sync.stale && (
                <p className="card-body flex flex-wrap items-center justify-between gap-2" role="status">
                    <span className="label-icon">
                        <AppIcon name="refresh" />
                        {t('feed.stale')}
                    </span>
                    <Button type="button" variant="secondary" icon="refresh" onClick={onNewest}>
                        {t('feed.refresh')}
                    </Button>
                </p>
            )}
            {sync.failed && (
                <p className="card-body flex flex-wrap items-center justify-between gap-2" role="alert">
                    <span className="label-icon field-error">
                        <AppIcon name="offline" />
                        {t('feed.check_failed')}
                    </span>
                    <Button type="button" variant="secondary" icon="refresh" onClick={() => void sync.check()}>
                        {t('state.retry')}
                    </Button>
                </p>
            )}
            {linked && (
                <section className="form-stack" aria-labelledby="linked">
                    <h2 id="linked" className="title-card label-icon">
                        <AppIcon name="link" />
                        {t('feed.linked')}
                    </h2>
                    {!linked.post ? (
                        <ForbiddenState text={t('feed.linked_unavailable')} />
                    ) : linked.post.id in sync.gone ? (
                        <GoneCard height={sync.gone[linked.post.id]} />
                    ) : (
                        <div data-post={linked.post.id} tabIndex={-1}>
                            <Card post={sync.patched[linked.post.id] ?? linked.post} />
                        </div>
                    )}
                </section>
            )}
            {posts.data.length === 0 && sync.revealed.length === 0 ? (
                empty
            ) : (
                <FeedList
                    items={posts.data}
                    revealed={sync.revealed}
                    changes={sync}
                    tab={tab}
                    zone={zone}
                    ranged={slice.ranged}
                    days={days}
                    silent={silent}
                    keys={keys}
                    sessionLimit={sessionLimit}
                    remaining={posts.remaining}
                    above={posts.above}
                    oldest={posts.oldest}
                    root={root}
                    onNewest={onNewest}
                />
            )}
            {tab !== 'all' && posts.data.length > 0 && (
                <Link href="/feed?tab=all" className={buttonClass('secondary')}>
                    <AppIcon name="home" />
                    {t('feed.to_everything')}
                </Link>
            )}
        </div>
    );
}
