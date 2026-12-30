import { Link, useRemember } from '@inertiajs/react';
import { useEffect, useRef, useState, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { AppIcon } from '../AppIcon';
import { filled } from '../LiveCount';
import { ForbiddenState } from '../States';
import { Avatar, Button, buttonClass } from '../ui';
import type { PostView } from '../posts/types';
import type { FeedDisplay } from './display';
import { Card, GoneCard } from './FeedCard';
import { FeedList } from './FeedList';
import { FeedStack } from './FeedStack';
import { goTo } from './scroll';
import { useFeedSync } from './sync';
import type { FeedFilters, FeedPosts, FeedTab, FeedWindow, Reading } from './types';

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
    refreshing = false,
    onTabs,
    empty,
    ordered,
    display,
}: {
    tab: Reading;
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
    /** The newest posts are being read. */
    refreshing?: boolean;
    onTabs: (tabs: FeedTab[]) => void;
    /** What to show where there is no post. */
    empty: ReactNode;
    /** The list is not by time: what is new has no place above it. */
    ordered: boolean;
    display: FeedDisplay;
}) {
    const t = useT();
    const cards = useRef<HTMLDivElement>(null);
    const sync = useFeedSync({ tab, filters, window: slice, items: posts.data, root: cards, onTabs });
    const [asking, setAsking] = useState<'reveal' | 'retry' | null>(null);
    // The first of the posts just asked for, to be gone to once it is on the page.
    const [first, setFirst] = useState<string | null>(null);
    useEffect(() => {
        const card = first && cards.current?.querySelector<HTMLElement>(`[data-post="${first}"]`);
        if (!card) return;
        goTo(card);
        setFirst(null);
    }, [first, sync.revealed]);
    const { count, authors } = sync.fresh;
    // A list that does not start at the newest cannot have new posts slipped in above it. Only
    // the pages that can tell say how much is above, so what was said last is kept.
    const [above, setAbove] = useRemember(posts.above ?? 0, `feed-above:${slice.key}`);
    useEffect(() => {
        if (posts.above !== undefined) setAbove(posts.above);
    }, [posts.above, setAbove]);
    const reveal = () => {
        if (ordered || above > 0 || posts.data.length === 0) return onNewest();
        setAsking('reveal');
        void sync
            .check(true)
            .then((delta) => {
                if (delta?.items?.length) setFirst(delta.items[0].id);
                // Too many to slip in: the feed is read again from the top.
                else if (delta && !delta.items && delta.fresh.count > 0) onNewest();
            })
            .finally(() => setAsking(null));
    };
    // A post opened by link stands on top, and is not listed a second time below.
    const linkedId = linked?.post?.id;
    const doubled = posts.data.find((item) => item.id === linkedId);
    const listed = linkedId === undefined ? posts.data : posts.data.filter((item) => item.id !== linkedId);
    const added = sync.revealed.filter((item) => item.id !== linkedId);
    useEffect(() => {
        if (doubled && !silent) void sendJson('PUT', '/feed/reads', { read: [doubled.id] }, true).catch(() => {});
    }, [doubled?.id, silent]);
    const retry = () => {
        setAsking('retry');
        void sync.check().finally(() => setAsking(null));
    };

    return (
        <div ref={cards} className="form-stack">
            {/* Said to a screen reader without moving the focus. */}
            <div role="status" className="feed-new">
                {count > 0 && (
                    <Button type="button" icon="move-up" busy={asking === 'reveal' || refreshing} onClick={reveal}>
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
                    <Button type="button" variant="secondary" icon="refresh" busy={refreshing} onClick={onNewest}>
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
                    <Button type="button" variant="secondary" icon="refresh" busy={asking === 'retry'} onClick={retry}>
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
                            {doubled?.stack && <FeedStack id={doubled.id} stack={doubled.stack} />}
                        </div>
                    )}
                </section>
            )}
            {posts.data.length === 0 && sync.revealed.length === 0 ? (
                empty
            ) : (
                <FeedList
                    items={listed}
                    revealed={added}
                    changes={sync}
                    tab={tab}
                    zone={zone}
                    ranged={slice.ranged}
                    days={days}
                    silent={silent}
                    keys={keys}
                    sessionLimit={sessionLimit}
                    remember={slice.key}
                    remaining={posts.remaining}
                    above={posts.above}
                    oldest={posts.oldest}
                    onNewest={onNewest}
                    refreshing={refreshing}
                    display={display}
                    folding={days && !filters.source && !filters.format && !filters.period && !filters.language}
                    explainQuery={new URLSearchParams({
                        tab,
                        ...filled({ ...filters }),
                        ...(slice.list ? { window: slice.list } : { slice: slice.slice }),
                    }).toString()}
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
