import { InfiniteScroll, router, usePage, useRemember } from '@inertiajs/react';
import { Fragment, useEffect, useRef, useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useSeen } from '../../lib/seen';
import { sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import { AppIcon } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Button } from '../ui';
import { When } from '../When';
import { dayIn, dayName } from './days';
import { FeedExplain } from '../FeedExplain';
import { usualDisplay, type FeedDisplay } from './display';
import { FeedCard, GoneCard, SkippedCard } from './FeedCard';
import { FeedReader } from './FeedReader';
import { FeedRollup } from './FeedRollup';
import { rollups, rowItems, type Row } from './rollups';
import { useCardKeys, useKeptPlace, useSteadyCards } from './scroll';
import type { PostView } from '../posts/types';
import type { FeedItem, Reading } from './types';

export interface ListChanges {
    gone: Record<string, number>;
    patched: Record<string, PostView>;
    waiting: Record<string, PostView>;
    update: (id: string) => void;
}

const unchanged: ListChanges = { gone: {}, patched: {}, waiting: {}, update: () => {} };

/** Marks the reader set on this screen, over what the list was loaded with. */
function useMarks(items: FeedItem[]) {
    const [marks, setMarks] = useRemember<Record<string, boolean>>({}, 'feed-marks');
    const [boundary, setBoundary] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [marking, setMarking] = useState<string | null>(null);
    const failed = () => toast('feed.mark_failed', 'error');
    const mark = (id: string, read: boolean) => {
        setMarking(id);

        return sendJson(read ? 'PUT' : 'DELETE', `/feed/reads/${id}`, {})
            .then(({ status }) => {
                if (status !== 200) return failed();
                setMarks((previous) => ({ ...previous, [id]: read }));
            })
            .catch(failed)
            .finally(() => setMarking(null));
    };
    const confirm = () => {
        // By when the posts came out, as the server marks them, whatever order they are shown in.
        const out = (item: FeedItem) => Date.parse(item.post.publishedAt ?? '');
        const chosen = items.find((item) => item.id === boundary);
        const until = chosen ? out(chosen) : Number.NaN;
        setBusy(true);
        sendJson('PUT', '/feed/reads/boundary', { post: boundary })
            .then(({ status }) => {
                if (status !== 200) return failed();
                setMarks((previous) => ({
                    ...previous,
                    ...Object.fromEntries(items.filter((item) => out(item) <= until).map((item) => [item.id, true])),
                }));
                setBoundary(null);
            })
            .catch(failed)
            .finally(() => setBusy(false));
    };

    /** Opened here, it counts as read without another word to the server. */
    const noted = (id: string) => {
        setMarks((previous) => ({ ...previous, [id]: true }));
        void sendJson('PUT', '/feed/reads', { read: [id] }, true).catch(() => {});
    };

    return {
        noted,
        unread: (item: FeedItem) => (item.id in marks ? !marks[item.id] : item.unread),
        marking: { mark: (id: string, read: boolean) => void mark(id, read), until: setBoundary, busy: marking },
        boundary,
        busy,
        confirm,
        cancel: () => setBoundary(null),
    };
}

/**
 * The posts of a feed, newest first, a page at a time in either direction and only when the
 * reader asks.
 */
export function FeedList({
    items,
    revealed = [],
    changes = unchanged,
    tab = 'all',
    zone = 'UTC',
    ranged = false,
    days = false,
    silent = false,
    keys = false,
    sessionLimit = 0,
    remember = '',
    remaining,
    above,
    oldest,
    onNewest,
    refreshing = false,
    explainQuery,
    display = usualDisplay,
    folding = false,
}: {
    items: FeedItem[];
    /** Posts slipped in above since the list was loaded. */
    revealed?: FeedItem[];
    changes?: ListChanges;
    tab?: Reading;
    zone?: string;
    ranged?: boolean;
    /** Whether a heading stands where one day ends and the next begins. */
    days?: boolean;
    silent?: boolean;
    keys?: boolean;
    sessionLimit?: number;
    /** Which reading of the feed what is remembered here belongs to. */
    remember?: string;
    remaining?: number;
    above?: number;
    oldest?: string | null;
    onNewest?: () => void;
    /** The newest posts are being read. */
    refreshing?: boolean;
    /** The list an explanation is asked about; none offers no explanation. */
    explainQuery?: string;
    display?: FeedDisplay;
    /** Whether runs of posts may be summed up: a list by time that nothing narrows. */
    folding?: boolean;
}) {
    const t = useT();
    const { props, rescuedProps } = usePage();
    const { locale } = props;
    const all = [...revealed.filter((one) => !items.some((item) => item.id === one.id)), ...items];
    const [opened, setOpened] = useRemember<string[]>([], `feed-rollups:${remember}`);
    const [skipped, setSkipped] = useRemember<string[]>([], `feed-skipped:${remember}`);
    // Posts the reader has had in front of them one by one are not summed up later, when a
    // further page brings more of the same kind, nor after coming back to the list.
    const [loose, setLoose] = useRemember({ zone, ids: [] as string[] }, `feed-loose:${remember}`);
    const stood = new Set(loose.zone === zone ? loose.ids : []);
    // What was just asked for with "Show new posts" is shown as cards, never inside a summary.
    const alone = new Set([...stood, ...revealed.map((item) => item.id)]);
    const rows: Row[] = folding
        ? rollups(all, zone, { night: display.nightRollup, day: display.dayRollup }, alone)
        : all.map((item) => ({ item }));
    useEffect(() => {
        if (!folding) return;
        const added = rows.flatMap((row) => ('item' in row && !stood.has(row.item.id) ? [row.item.id] : []));
        if (added.length > 0) setLoose({ zone, ids: [...stood, ...added] });
    });
    // Which cards are on the page: the watchers of the list start over when it changes.
    const signature = [...all.map((item) => item.id), ...opened, ...skipped].join(' ');
    // By time, whatever the page shows where: a post that is folded away, passed over or
    // withdrawn breaks a stretch read through at its own place.
    const order = all.map((item) => (item.id in changes.gone || skipped.includes(item.id) ? '' : item.id));
    const list = useSeen(signature, { tab, ranged, zone, silent, order });
    const kept = useKeptPlace(list, signature);
    useSteadyCards(list, signature);
    useCardKeys(list, keys);
    const marks = useMarks(all);
    const [explaining, setExplaining] = useState<string | null>(null);
    const [reading, setReading] = useState<string | null>(null);
    const shown = (item: FeedItem) => changes.patched[item.id] ?? item.post;
    /** A stacked copy that was withdrawn leaves the stack. */
    const standing = (item: FeedItem): FeedItem => {
        if (!item.stack) return item;
        const versions = item.stack.versions.filter((version) => !(version.id in changes.gone));
        const people = new Set(versions.map((version) => version.author.id)).size;

        return { ...item, stack: versions.length > 1 ? { ...item.stack, versions, people } : null };
    };
    const read = all.find((item) => item.id === reading && !(item.id in changes.gone));
    // One line, below the last post that is new: what the reader wrote is neither new nor old.
    const visit = days ? rows.map((row) => rowItems(row).some((item) => item.newSinceVisit)).lastIndexOf(true) + 1 : 0;
    const [refused, setRefused] = useState(false);
    const [allowed, setAllowed] = useRemember(sessionLimit, `feed-allowed:${remember}`);
    // The server says the counts with the pages that can: the last one said holds.
    const [counts, setCounts] = useState({ remaining, above, oldest });
    // Weekdays and months are written by the browser, so the first render shows the plain date.
    const [local, setLocal] = useState(false);
    useEffect(() => setLocal(true), []);
    useEffect(
        () =>
            setCounts((held) => ({
                remaining: remaining ?? held.remaining,
                above: above ?? held.above,
                oldest: oldest ?? held.oldest,
            })),
        [remaining, above, oldest, signature],
    );
    // A page the server could not read comes back without the posts, named as rescued.
    const failed = rescuedProps?.includes('posts') || refused;
    const total = items.length + (counts.remaining ?? 0) + (counts.above ?? 0);
    const day = (item: FeedItem) => (item.post.publishedAt ? dayIn(item.post.publishedAt, zone) : '');
    // Left to itself the component would hold the list's own box in place, which does not move
    // when posts are added inside it, and undo what keeps the card being read where it is.
    const unheld = useRef<HTMLSpanElement>(null);
    const scrollParams = {
        onBeforeUpdate: () => kept(),
        onStart: () => setRefused(false),
        onHttpException: () => setRefused(true),
        onNetworkError: () => setRefused(true),
    };
    // Numbered by where it stands among all the posts, summed up or not.
    const card = (item: FeedItem) =>
        item.id in changes.gone ? (
            <GoneCard key={item.id} height={changes.gone[item.id]} />
        ) : skipped.includes(item.id) ? (
            <SkippedCard
                key={item.id}
                id={item.id}
                name={item.post.author.name}
                onUndo={() => setSkipped(skipped.filter((id) => id !== item.id))}
            />
        ) : (
            <FeedCard
                key={item.id}
                item={standing(item)}
                post={changes.patched[item.id]}
                unread={marks.unread(item)}
                updated={item.id in changes.waiting ? () => changes.update(item.id) : undefined}
                marking={marks.marking}
                onExplain={explainQuery === undefined ? undefined : () => setExplaining(item.id)}
                display={display}
                position={all.indexOf(item) + 1}
                onRead={() => {
                    setReading(item.id);
                    if (!silent) marks.noted(item.id);
                }}
                onSkip={() => setSkipped([...skipped, item.id])}
            />
        );
    const problem = (loading: boolean) =>
        failed &&
        !loading && (
            <p role="alert" className="pending field-error">
                <AppIcon name="error" />
                <span>{t('feed.more_failed')}</span>
            </p>
        );

    return (
        <div>
            <span ref={unheld} hidden />
            <InfiniteScroll
                data="posts"
                itemsElement={unheld}
                manual
                preserveUrl
                params={scrollParams}
                previous={({ fetch, hasMore, loading }) =>
                    hasMore && (
                        <div className="form-stack">
                            <Button
                                type="button"
                                variant="secondary"
                                icon={failed ? 'refresh' : 'collapse'}
                                busy={loading}
                                className="w-full"
                                onClick={fetch}
                            >
                                {t(failed ? 'state.retry' : 'feed.show_newer')}
                            </Button>
                            {loading && <Skeleton shape="post" />}
                            {problem(loading)}
                        </div>
                    )
                }
                next={({ fetch, hasMore, loading }) => (
                    <div className="form-stack">
                        {loading && <Skeleton shape="post" />}
                        {problem(loading)}
                        {total > items.length && (
                            <div>
                                <p className="muted">
                                    {t('feed.progress', {
                                        shown: items.length,
                                        total,
                                        left: counts.remaining ?? 0,
                                    })}
                                </p>
                                <progress
                                    className="progress"
                                    max={total}
                                    value={total - (counts.remaining ?? 0)}
                                    aria-label={t('feed.progress_label')}
                                />
                            </div>
                        )}
                        {hasMore && allowed > 0 && items.length >= allowed ? (
                            <div className="card-body form-stack" role="status">
                                <p className="label-icon">
                                    <AppIcon name="pause" />
                                    {t('feed.session_limit', { count: items.length })}
                                </p>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="play"
                                    busy={loading}
                                    onClick={() => {
                                        setAllowed(items.length + sessionLimit);
                                        fetch();
                                    }}
                                >
                                    {t('feed.continue')}
                                </Button>
                            </div>
                        ) : hasMore ? (
                            <Button
                                type="button"
                                variant="secondary"
                                icon={failed ? 'refresh' : 'expand'}
                                busy={loading}
                                className="w-full"
                                onClick={fetch}
                            >
                                {t(failed ? 'state.retry' : 'feed.show_more')}
                            </Button>
                        ) : (
                            <div className="form-stack text-center">
                                <p className="muted label-icon justify-center">
                                    <AppIcon name="done" />
                                    {t('feed.end')}
                                </p>
                                {counts.oldest && (
                                    <p className="muted">
                                        <When text="feed.oldest" at={counts.oldest} />
                                    </p>
                                )}
                                {onNewest && (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="refresh"
                                        busy={refreshing}
                                        onClick={onNewest}
                                    >
                                        {t('feed.show_newest')}
                                    </Button>
                                )}
                            </div>
                        )}
                    </div>
                )}
            >
                <div
                    ref={list}
                    role="feed"
                    aria-label={t('feed.posts')}
                    className={`feed-list feed-list-${display.layout} ${display.focus ? 'feed-focus' : ''} ${
                        display.hints ? '' : 'feed-no-hints'
                    }`}
                >
                    {rows.map((row, index) => {
                        const first = rowItems(row)[0];
                        const before = index > 0 ? rowItems(rows[index - 1])[0] : null;

                        return (
                            <Fragment key={'item' in row ? row.item.id : row.rollup.key}>
                                {days && day(first) !== '' && (!before || day(before) !== day(first)) && (
                                    <p className="feed-day">
                                        <AppIcon name="calendar" />
                                        <time dateTime={day(first)}>
                                            {local ? dayName(day(first), locale) : day(first)}
                                        </time>
                                    </p>
                                )}
                                {index > 0 && index === visit && (
                                    <p className="feed-boundary">
                                        <AppIcon name="clock" />
                                        {t('feed.last_visit_here')}
                                    </p>
                                )}
                                {'item' in row ? (
                                    card(row.item)
                                ) : (
                                    <FeedRollup
                                        rollup={row.rollup}
                                        gone={changes.gone}
                                        zone={zone}
                                        open={opened.includes(row.rollup.key)}
                                        onToggle={() =>
                                            setOpened(
                                                opened.includes(row.rollup.key)
                                                    ? opened.filter((key) => key !== row.rollup.key)
                                                    : [...opened, row.rollup.key],
                                            )
                                        }
                                        card={card}
                                    />
                                )}
                            </Fragment>
                        );
                    })}
                </div>
            </InfiniteScroll>
            <FeedReader post={read ? shown(read) : null} width={display.readerWidth} onClose={() => setReading(null)} />
            <FeedExplain post={explaining} query={explainQuery ?? ''} onClose={() => setExplaining(null)} />
            <ConfirmDialog
                open={marks.boundary !== null}
                title={t('feed.mark_until_title')}
                text={t('feed.mark_until_text')}
                confirmLabel={t('feed.mark_until')}
                icon="list-check"
                variant="primary"
                busy={marks.busy}
                onConfirm={marks.confirm}
                onClose={marks.cancel}
            />
        </div>
    );
}

/** The list could not be read at all: not the same as a feed with nothing in it. */
export function FeedFailed({ onRead }: { onRead?: () => void }) {
    const t = useT();
    const action = useAction<'retry'>();

    return (
        <ErrorState
            text={t('feed.failed')}
            busy={action.running === 'retry'}
            onRetry={() =>
                router.reload(action.track('retry', { only: ['posts'], reset: ['posts'], onSuccess: onRead }))
            }
        />
    );
}
