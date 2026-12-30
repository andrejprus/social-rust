import { Link, useRemember } from '@inertiajs/react';
import { useId, useRef, type PointerEvent } from 'react';

import { ownName } from '../../lib/languages';
import { useT, type Key } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { useViewed } from '../../lib/viewed';
import { AppIcon } from '../AppIcon';
import { IconButton } from '../IconButton';
import { Menu, type MenuItem } from '../Menu';
import { PostArticle, type ArticleView } from '../posts/PostArticle';
import { PostBody } from '../posts/PostBody';
import { ReactionBar } from '../reactions/ReactionBar';
import type { PostView } from '../posts/types';
import { Avatar, Button, buttonClass } from '../ui';
import { flatBlocks, headline, readingMinutes, swiped, teaser, usualDisplay, type FeedDisplay } from './display';
import { FeedDate } from './FeedDate';
import { When } from '../When';
import { FeedStack } from './FeedStack';
import type { FeedItem } from './types';

/** What the reader can say about how far they have read, on one card. */
export interface Marking {
    mark: (id: string, read: boolean) => void;
    until: (id: string) => void;
    /** The post whose mark is being saved. */
    busy: string | null;
}

/** A sideways flick of a finger passes a card over; what scrolls sideways itself is left be. */
function useSwipe(direction: FeedDisplay['swipe'], skip?: () => void) {
    const start = useRef<{ x: number; y: number } | null>(null);
    if (direction === 'off' || !skip) return {};

    return {
        onPointerDown: (event: PointerEvent<HTMLElement>) => {
            const held = (event.target as HTMLElement).closest('a, button, pre, table, input, [data-noswipe]');
            start.current = event.pointerType === 'touch' && !held ? { x: event.clientX, y: event.clientY } : null;
        },
        onPointerUp: (event: PointerEvent<HTMLElement>) => {
            const from = start.current;
            start.current = null;
            if (from && swiped(from, { x: event.clientX, y: event.clientY }, direction)) skip();
        },
        onPointerCancel: () => {
            start.current = null;
        },
    };
}

/** The first words of a long post, with the rest a key press away. */
function Teaser({ post, max }: { post: PostView; max: number }) {
    const t = useT();
    const id = useId();
    const [open, setOpen] = useRemember(false, `feed-open:${post.id}`);
    const short = teaser(post.blocks, max);

    return (
        <div>
            <div id={id}>
                <PostBody blocks={open ? post.blocks : short.blocks} language={post.language} level={2} />
            </div>
            {short.cut && (
                <Button
                    type="button"
                    variant="secondary"
                    icon={open ? 'collapse' : 'expand'}
                    aria-expanded={open}
                    aria-controls={id}
                    onClick={() => setOpen(!open)}
                >
                    {t(open ? 'feed.show_less' : 'feed.read_more')}
                </Button>
            )}
        </div>
    );
}

/** What is said under the author: how long it reads, in which language and why it is here. */
function Details({ item, post, display }: { item: FeedItem; post: PostView; display: FeedDisplay }) {
    const t = useT();
    const path = {
        own: t('feed.path_own'),
        followed: t('feed.path_followed', { name: post.author.name }),
        topic: t('feed.path_topic', { topic: item.topic ? t(`interest.${item.topic}` as Key) : '' }),
        friend: t('feed.path_friend', { name: post.author.name }),
        set: t('feed.path_set'),
    };
    if (!display.readingTime && !display.language && !(display.sourcePath && item.from)) return null;

    return (
        <p className="chips muted text-sm">
            {display.readingTime && (
                <span className="label-icon">
                    <AppIcon name="clock" />
                    {t('feed.reading_time', { count: readingMinutes(post.blocks) })}
                </span>
            )}
            {display.language && post.language && (
                <span className="status status-quiet" lang={post.language}>
                    <AppIcon name="about" />
                    {ownName(post.language)}
                </span>
            )}
            {display.sourcePath && item.from && (
                <span className="label-icon">
                    <AppIcon name="rss" />
                    {path[item.from]}
                </span>
            )}
        </p>
    );
}

export interface FeedCardProps {
    item: FeedItem;
    /** The post as it is now, where it changed since the list was loaded. */
    post?: PostView;
    unread?: boolean;
    /** Shows the corrected words, where some are waiting. */
    updated?: () => void;
    marking?: Marking;
    /** Asks why the post stands where it does. */
    onExplain?: () => void;
    display?: FeedDisplay;
    position?: number;
    /** Opens the post alone, without the panels around it. */
    onRead?: () => void;
    /** Passes it over for now. */
    onSkip?: () => void;
}

/** One post of a feed, with what marks it out and the ways to deal with it. */
export function FeedCard({
    item,
    post = item.post,
    unread = item.unread,
    updated,
    marking,
    onExplain,
    display = usualDisplay,
    position,
    onRead,
    onSkip,
}: FeedCardProps) {
    const t = useT();
    const id = useId();
    const swipe = useSwipe(display.swipe, onSkip);
    const viewed = useViewed<HTMLDivElement>(post.id, item.from === 'topic' ? 'topic' : 'feed');
    const skippable = display.swipe === 'off' ? undefined : onSkip;
    const opened = () => void sendJson('PUT', '/feed/reads', { read: [item.id] }, true).catch(() => {});
    const name = { name: post.author.name };

    const rare: MenuItem[] = [
        ...(marking
            ? [{ label: t('feed.mark_until'), icon: 'list-check' as const, onSelect: () => marking.until(item.id) }]
            : []),
        ...(onExplain ? [{ label: t('feed.why'), icon: 'about' as const, onSelect: onExplain }] : []),
    ];
    const actions = (marking || onExplain || skippable) && (
        <div className="flex flex-wrap items-center justify-end gap-1">
            {marking && (
                <IconButton
                    icon={unread ? 'done' : 'pending'}
                    label={t(unread ? 'feed.mark_read' : 'feed.mark_unread')}
                    busy={marking.busy === item.id}
                    onClick={() => marking.mark(item.id, unread)}
                />
            )}
            {skippable && <IconButton icon="forward" label={t('feed.skip')} onClick={skippable} />}
            {display.rareInMenu
                ? rare.length > 0 && (
                      <Menu
                          label={t('feed.marks', name)}
                          icon="expand"
                          trigger={<AppIcon name="list" />}
                          triggerClass="control-button"
                          items={rare}
                      />
                  )
                : rare.map((entry) => (
                      <IconButton
                          key={entry.label}
                          icon={entry.icon as 'about'}
                          label={entry.label}
                          onClick={entry.onSelect}
                      />
                  ))}
        </div>
    );
    const open = (
        <>
            <Link
                href={`/posts/${post.id}`}
                className={buttonClass('secondary')}
                aria-label={t('feed.open_post', name)}
                onClick={opened}
            >
                <AppIcon name="reveal" />
                {t('posts.open')}
            </Link>
            {typeof post.comments === 'number' && (
                <Link href={`/posts/${post.id}#replies-title`} className="link" onClick={opened}>
                    <AppIcon name="messages" />
                    {t('comments.count', { count: post.comments })}
                </Link>
            )}
            {onRead && (
                <Button type="button" variant="secondary" icon="about" onClick={onRead}>
                    {t('feed.read_here')}
                </Button>
            )}
        </>
    );
    const foot = (
        <div className="flex flex-wrap items-center gap-2">
            {open}
            {display.actions === 'bottom' && <div className="ml-auto">{actions}</div>}
        </div>
    );
    const date = post.publishedAt && <FeedDate at={post.publishedAt} full={display.dates === 'full'} />;
    const view: ArticleView = {
        position,
        initials: display.avatars === 'initials',
        date,
        skip: true,
        details: <Details item={item} post={post} display={display} />,
        body: display.teaser > 0 ? <Teaser post={post} max={display.teaser} /> : undefined,
    };
    const compact = display.layout === 'list' || display.layout === 'grid';
    const picture = display.layout === 'grid' ? flatBlocks(post.blocks).find((block) => block.type === 'image') : null;

    // The wrapper takes the focus by the J and K keys and when a neighbour is taken off.
    return (
        <div
            ref={viewed}
            data-post={item.id}
            tabIndex={-1}
            className={`feed-item ${unread ? 'feed-item-unread' : ''} ${skippable ? 'feed-swipe' : ''}`}
            {...swipe}
        >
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
                {display.actions === 'top' && actions}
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
            {compact ? (
                <article
                    className="card-body form-stack"
                    aria-labelledby={id}
                    aria-posinset={position}
                    aria-setsize={position ? -1 : undefined}
                >
                    {picture?.type === 'image' && (
                        <img src={picture.url} alt={picture.alt} loading="lazy" className="feed-tile-picture" />
                    )}
                    <header className="flex items-center gap-2">
                        {display.layout === 'list' && (
                            <Avatar
                                user={view.initials ? { ...post.author, avatarUrl: null } : post.author}
                                className="avatar-small"
                            />
                        )}
                        <h2 id={id} className="min-w-0 truncate font-semibold">
                            {post.author.name}
                        </h2>
                        <span className="muted ml-auto text-sm">{date}</span>
                    </header>
                    {post.coauthors.length > 0 && (
                        <p className="muted break-words">
                            {t('coauthors.with')}{' '}
                            {post.coauthors.map((person, index) => (
                                <span key={person.id}>
                                    {index > 0 && ', '}
                                    <Link href={`/u/${person.handle}`} className="link">
                                        {person.name}
                                    </Link>
                                </span>
                            ))}
                        </p>
                    )}
                    {post.editedAt && (
                        <p className="muted label-icon text-sm">
                            <AppIcon name="edit" />
                            <When text="posts.edited_on" at={post.editedAt} time />
                        </p>
                    )}
                    <p className="line-clamp-3 break-words" lang={post.language}>
                        {headline(post.blocks)}
                    </p>
                    <Details item={item} post={post} display={display} />
                    {post.reactions && <ReactionBar target="post" id={post.id} summary={post.reactions} />}
                    {foot}
                </article>
            ) : (
                <PostArticle post={post} level={2} voting={false} view={view}>
                    {foot}
                </PostArticle>
            )}
            {item.stack && <FeedStack id={item.id} stack={item.stack} />}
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

/** A card the reader passed over, with the way back. */
export function SkippedCard({ id, name, onUndo }: { id: string; name: string; onUndo: () => void }) {
    const t = useT();

    return (
        <div data-holds={id} className="card-body flex flex-wrap items-center justify-between gap-2">
            <p className="muted label-icon" role="status">
                <AppIcon name="forward" />
                {t('feed.skipped', { name })}
            </p>
            <Button type="button" variant="secondary" icon="undo" onClick={onUndo}>
                {t('feed.skip_undo')}
            </Button>
        </div>
    );
}

/** A post as a list shows it outside the feed's own order: the post a link pointed at. */
export function Card({ post }: { post: PostView }) {
    const t = useT();

    return (
        <PostArticle post={post} level={2} voting={false}>
            <Link
                href={`/posts/${post.id}`}
                className={buttonClass('secondary')}
                aria-label={t('feed.open_post', { name: post.author.name })}
                onClick={() => void sendJson('PUT', '/feed/reads', { read: [post.id] }, true).catch(() => {})}
            >
                <AppIcon name="reveal" />
                {t('posts.open')}
            </Link>
        </PostArticle>
    );
}
