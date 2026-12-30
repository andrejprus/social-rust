import { Link, router, usePage, useRemember } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { FeedBody } from '../../components/feed/FeedBody';
import { dayName } from '../../components/feed/days';
import type { FeedDisplay } from '../../components/feed/display';
import { GoToDay, ToTop, type Place } from '../../components/feed/FeedJump';
import { FeedFailed } from '../../components/feed/FeedList';
import { FeedWelcome } from '../../components/feed/FeedWelcome';
import { topCard } from '../../components/feed/scroll';
import { SetCover, useSetHotkeys, type OpenSet, type SetTab } from '../../components/feed/sets';
import {
    orderIcons,
    tabIcons,
    type FeedFilters,
    type FeedOrder,
    type FeedPosts,
    type FeedTab,
    type FeedWindow,
    type Reading,
    type SourceChoice,
    type Suggestion,
} from '../../components/feed/types';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { UndoPublication } from '../../components/posts/UndoPublication';
import type { PostView } from '../../components/posts/types';
import { Avatar, Button, buttonClass, EmptyState } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { inApp } from '../../layouts/frames';

interface Props {
    /** Absent where reading it failed. */
    posts?: FeedPosts;
    tab: Reading;
    tabs: { key: FeedTab; hasNew: boolean }[];
    filters: FeedFilters;
    sources: SourceChoice[];
    languages: string[];
    order: FeedOrder;
    display: FeedDisplay;
    welcome: { first: boolean; starting: boolean };
    resumed: boolean;
    /** What the reader's own rules keep out here, and whether they are set aside. */
    rules: { skipped: number; first: string | null; off: boolean };
    linked: { post: PostView | null } | null;
    published?: { id: string; undoUntil: string | null } | null;
    window: FeedWindow;
    /** The day asked for and the nearest one with posts. */
    day: { asked: string; shown: string | null } | null;
    zone: string;
    sessionLimit: number;
    keys: boolean;
    historyPrivate: boolean;
    /** The reader's sets: their tabs and the one being read. */
    sets: { tabs: SetTab[]; open: OpenSet | null };
    /** New posts in each set since it was last opened; read after the page. */
    setCounts?: Record<string, number>;
    suggestions?: Suggestion[];
    sample?: PostView[];
}

/** Hidden while scrolling down, back and held at the top as soon as the reader turns. */
function useHeldOnScrollUp() {
    const [held, setHeld] = useState(false);

    useEffect(() => {
        let last = window.scrollY;
        const onScroll = () => {
            const now = window.scrollY;
            if (Math.abs(now - last) < 8) return;
            setHeld(now < last && now > 0);
            last = now;
        };
        window.addEventListener('scroll', onScroll, { passive: true });

        return () => window.removeEventListener('scroll', onScroll);
    }, []);

    return held;
}

const emptyIcons: Record<NonNullable<FeedPosts['empty']>, IconName> = {
    filtered: 'filter',
    no_sources: 'user-plus',
    muted: 'hide',
    quiet: 'posts',
    rules: 'filter',
    criteria: 'filter',
    window: 'calendar',
    unavailable: 'forbidden',
};

export default function Feed({
    posts,
    tab,
    tabs,
    filters,
    sources,
    languages,
    order,
    display,
    welcome,
    resumed,
    rules,
    linked,
    published = null,
    window: slice,
    day,
    zone: cut,
    sessionLimit,
    keys,
    historyPrivate,
    sets,
    setCounts,
    suggestions,
    sample,
}: Props) {
    const t = useT();
    const { locale } = usePage().props;
    const user = usePage().props.user!;
    const action = useAction<'refresh' | 'filters' | 'day' | 'rules' | 'pin'>();
    // Days are cut where the reader's own clock cuts them, known once the page is in the browser.
    const [zone, setZone] = useState(cut);
    useEffect(() => setZone(Intl.DateTimeFormat().resolvedOptions().timeZone || cut), [cut]);
    const [bookmark, setBookmark] = useRemember<Place | null>(null, 'feed-bookmark');
    // Feeds that gained something while this page was open.
    const [gained, setGained] = useState<FeedTab[]>([]);
    const [dated, setDated] = useState(false);
    useEffect(() => setDated(true), []);
    const held = useHeldOnScrollUp();
    const narrowing = useLatched(action.running === 'filters');
    // Filters that could not be applied leave the old posts behind: they are not the answer.
    const [unfiltered, setUnfiltered] = useState(false);
    const rescued = usePage().rescuedProps?.includes('posts') ?? false;
    const notice = useRef<HTMLElement>(null);
    const any = { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const };

    // After publishing the reader lands back here, on what just happened.
    useEffect(() => {
        notice.current?.focus();
    }, [published?.id]);

    const fields: FilterField[] = [
        {
            name: 'source',
            label: t('feed.filter_source'),
            icon: 'rss',
            options: [
                any,
                ...sources.map((source) => ({
                    value: source.value,
                    label: source.name ?? t(`interest.${source.topic}` as Key),
                    icon: (source.topic ? 'list' : 'user') as IconName,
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
                { value: 'poll', label: t('posts.format_poll'), icon: 'polls' },
                { value: 'link', label: t('posts.format_link'), icon: 'link' },
            ],
        },
        {
            name: 'period',
            label: t('feed.filter_period'),
            icon: 'calendar',
            options: [
                any,
                { value: 'today', label: t('feed.period_today'), icon: 'clock' },
                { value: 'since_yesterday', label: t('feed.period_since_yesterday'), icon: 'history' },
                { value: 'week', label: t('feed.period_week'), icon: 'calendar' },
            ],
        },
        {
            name: 'read',
            label: t('feed.filter_read'),
            icon: 'reveal',
            options: [any, { value: 'unread', label: t('feed.unread_only'), icon: 'pending' }],
        },
        {
            name: 'language',
            label: t('posts.language'),
            icon: 'about',
            options: [
                any,
                ...languages.map((code) => ({
                    value: code,
                    label: t(`language.${code}` as Key),
                    icon: 'about' as const,
                })),
            ],
        },
    ];
    const narrowed = fields.some((field) => filters[field.name as keyof FeedFilters]);
    useSetHotkeys(sets.tabs, keys);
    // Which set is read goes along with whatever else is asked of the feed.
    const open = sets.open;
    const inSet: Record<string, string> = filters.set ? { set: filters.set } : {};
    const shownSets = sets.tabs.filter((set) => set.onHome || set.id === open?.id);
    // Only the list and what follows from the filters is asked for again.
    const apply = (values: FilterValues) =>
        router.get(
            '/feed',
            { tab, ...filled(values), ...inSet },
            action.track('filters', {
                only: ['posts', 'filters', 'resumed', 'window', 'day', 'rules'],
                reset: ['posts'],
                preserveState: true,
                preserveScroll: true,
                onStart: () => setUnfiltered(false),
                onSuccess: (page) => setUnfiltered(page.rescuedProps.includes('posts')),
            }),
        );
    // A jump reads the list again from elsewhere; the page and its bookmark stay.
    const jump = (where: { date: string } | { at: string }) =>
        router.get(
            '/feed',
            { tab, ...filled({ ...filters }), zone, ...where },
            action.track('day', {
                only: ['posts', 'filters', 'resumed', 'window', 'day', 'rules'],
                reset: ['posts'],
                preserveState: true,
            }),
        );
    const toDay = (date: string) => {
        const reading = topCard(document.body)?.dataset.post;
        setBookmark(reading ? { post: reading } : null);
        jump({ date });
    };
    // The wish for the newest is for this once: it does not stay in the address.
    // The filters stay: what was counted as new matched them.
    const newest = () => {
        const chosen = { tab, ...filled({ ...filters }) };
        router.get(
            '/feed',
            { ...chosen, fresh: 1 },
            action.track('refresh', {
                preserveState: false,
                onSuccess: () =>
                    router.replace({
                        url: `/feed?${new URLSearchParams(chosen)}`,
                        preserveState: true,
                        preserveScroll: true,
                    }),
            }),
        );
    };

    return (
        <>
            <header className={held ? 'feed-head is-held' : 'feed-head'}>
                <h1 className="title-page">{t('nav.home')}</h1>
                <p className="status status-quiet">
                    <AppIcon name={orderIcons[tab === 'set' ? 'newest' : order]} />
                    {t(`feed.order_${tab === 'set' ? 'newest' : order}`)}
                </p>
                <div className="ml-auto flex flex-wrap gap-2">
                    <GoToDay zone={zone} busy={action.running === 'day'} onDay={toDay} />
                    <Button
                        type="button"
                        variant="secondary"
                        icon="refresh"
                        busy={action.running === 'refresh'}
                        onClick={newest}
                    >
                        {t('feed.refresh')}
                    </Button>
                    <Link
                        href="/settings/feed"
                        className={buttonClass('secondary')}
                        aria-label={t('feed.settings_link')}
                    >
                        <AppIcon name="settings" />
                        {t('nav.settings')}
                    </Link>
                </div>
            </header>
            {published && (
                <section ref={notice} tabIndex={-1} className="card-body form-stack" aria-label={t('posts.published')}>
                    <p className="label-icon">
                        <AppIcon name="success" />
                        {t('posts.published')}
                    </p>
                    <div className="flex flex-wrap items-start gap-2">
                        <Link href={`/posts/${published.id}`} className={buttonClass('secondary')}>
                            <AppIcon name="reveal" />
                            {t('posts.open')}
                        </Link>
                        {published.undoUntil && <UndoPublication post={published.id} until={published.undoUntil} />}
                    </div>
                </section>
            )}
            <section className="card-body form-stack" aria-label={t('posts.launcher')}>
                <div className="flex items-center gap-3">
                    <Avatar user={user} />
                    <p className="min-w-0 truncate font-semibold">{t('home.welcome', { name: user.firstName })}</p>
                </div>
                {user.verified ? (
                    <div className="flex flex-wrap gap-2">
                        <Link href="/posts/create?from=/feed" className={`${buttonClass()} flex-auto`}>
                            <AppIcon name="edit" />
                            {t('posts.launcher')}
                        </Link>
                        <Link href="/posts" className={buttonClass('secondary')}>
                            <AppIcon name="posts" />
                            {t('posts.yours')}
                        </Link>
                        <Link href="/feed/sources" className={buttonClass('secondary')}>
                            <AppIcon name="rss" />
                            {t('feed.sources')}
                        </Link>
                        <Link href="/feed/history" className={buttonClass('secondary')}>
                            <AppIcon name="history" />
                            {t('feed.history')}
                        </Link>
                        <Link href="/feed/rules" className={buttonClass('secondary')}>
                            <AppIcon name="filter" />
                            {t('feed.rules')}
                        </Link>
                        <Link href="/feed/sets" className={buttonClass('secondary')}>
                            <AppIcon name="list" />
                            {t('feedsets.title')}
                        </Link>
                    </div>
                ) : (
                    <>
                        <p className="muted">{t('posts.confirm_first')}</p>
                        <Link href="/feed/history" className={buttonClass('secondary')}>
                            <AppIcon name="history" />
                            {t('feed.history')}
                        </Link>
                    </>
                )}
                {!user.avatarUrl && (
                    <Link href="/settings/profile" className={buttonClass('secondary')}>
                        <AppIcon name="photo" />
                        {t('home.add_photo')}
                    </Link>
                )}
            </section>
            {welcome.starting && <FeedWelcome first={welcome.first} suggestions={suggestions} sample={sample} />}
            <nav aria-label={t('feed.tabs')} className="tabs card-body">
                {shownSets.map((set) => (
                    <Link
                        key={set.id}
                        href={`/feed?set=${set.id}`}
                        aria-current={set.id === open?.id ? 'page' : undefined}
                        aria-keyshortcuts={keys && set.hotkey !== null ? String(set.hotkey) : undefined}
                        className="tabs-tab"
                    >
                        <SetCover cover={set.cover} picture={set.picture} />
                        {set.name}
                        {set.id !== open?.id && (setCounts?.[set.id] ?? 0) > 0 && (
                            <>
                                <span aria-hidden="true" className="count">
                                    {setCounts![set.id]}
                                </span>
                                <span className="sr-only">
                                    {t('feedsets.new_count', { count: setCounts![set.id] })}
                                </span>
                            </>
                        )}
                    </Link>
                ))}
                {tabs.map(({ key, hasNew }) => (
                    <Link
                        key={key}
                        href={`/feed?tab=${key}`}
                        aria-current={key === tab ? 'page' : undefined}
                        className="tabs-tab"
                    >
                        <AppIcon name={tabIcons[key]} />
                        {t(`feed.tab_${key}`)}
                        {(hasNew || (key !== tab && gained.includes(key))) && (
                            <>
                                <span aria-hidden="true" className="feed-dot" />
                                <span className="sr-only">{t('feed.has_new')}</span>
                            </>
                        )}
                    </Link>
                ))}
            </nav>
            {open && (
                <section className="card-body form-stack" aria-labelledby="open-set">
                    <h2 id="open-set" className="title-card label-icon break-words">
                        <SetCover cover={open.cover} picture={open.picture} />
                        {open.name}
                    </h2>
                    {open.description && <p className="muted break-words">{open.description}</p>}
                    {open.updates && (
                        <p className="status status-warn">
                            <AppIcon name="refresh" />
                            {t('feedsets.origin_waiting', { name: open.name })}
                        </p>
                    )}
                    <Link href={`/feed/sets/${open.id}`} className={buttonClass('secondary')}>
                        <AppIcon name="edit" />
                        {t('feedsets.manage')}
                    </Link>
                </section>
            )}
            <FilterPanel
                fields={fields}
                value={{ ...filters }}
                status={(values) => <LiveCount url={`/feed/count?tab=${tab}`} values={{ ...values, ...inSet }} />}
                busy={action.running === 'filters'}
                onApply={apply}
            />
            {resumed && (
                <p className="card-body flex flex-wrap items-center justify-between gap-2">
                    <span className="label-icon">
                        <AppIcon name="history" />
                        {t('feed.resumed')}
                    </span>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="move-up"
                        busy={action.running === 'refresh'}
                        onClick={newest}
                    >
                        {t('feed.show_newest')}
                    </Button>
                </p>
            )}
            {(day || bookmark) && (
                <div className="card-body flex flex-wrap items-center justify-between gap-2" role="status">
                    {day && (
                        <span className="label-icon">
                            <AppIcon name="calendar" />
                            {day.shown === null
                                ? t('feed.day_none', { day: dated ? dayName(day.asked, locale) : day.asked })
                                : t(day.shown === day.asked ? 'feed.day_shown' : 'feed.day_nearest', {
                                      day: dated ? dayName(day.shown, locale) : day.shown,
                                  })}
                        </span>
                    )}
                    {bookmark && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="undo"
                            busy={action.running === 'day'}
                            onClick={() => {
                                jump({ at: bookmark.post });
                                setBookmark(null);
                            }}
                        >
                            {t('feed.return')}
                        </Button>
                    )}
                </div>
            )}
            {(rules.skipped > 0 || rules.off) && (
                <div className="card-body flex flex-wrap items-center justify-between gap-2">
                    <span className="label-icon">
                        <AppIcon name={rules.off ? 'pause' : 'hide'} />
                        {rules.off ? t('feed.rules_off') : t('feed.rules_skipped', { count: rules.skipped })}
                    </span>
                    {rules.off && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="play"
                            busy={action.running === 'rules'}
                            onClick={() => router.put('/feed/rules/session', {}, action.track('rules', {}))}
                        >
                            {t('feed.rules_restore')}
                        </Button>
                    )}
                    {rules.first && (
                        <Link
                            href={`/feed?${new URLSearchParams({ tab, ...inSet, post: rules.first })}`}
                            className={buttonClass('secondary')}
                        >
                            <AppIcon name="reveal" />
                            {t('feed.rules_show_one')}
                        </Link>
                    )}
                    <Link href="/feed/rules" className={buttonClass('secondary')}>
                        <AppIcon name="filter" />
                        {t('feed.rules')}
                    </Link>
                </div>
            )}
            {slice.list && (
                <div className="flex flex-wrap items-center gap-2">
                    <Button
                        type="button"
                        variant="secondary"
                        icon={slice.pinned ? 'unpin' : 'pin'}
                        busy={action.running === 'pin'}
                        onClick={() => {
                            const options = action.track('pin', { preserveScroll: true, preserveState: true });
                            if (slice.pinned) router.delete('/feed/pin', options);
                            else router.put('/feed/pin', { window: slice.list! }, options);
                        }}
                    >
                        {t(slice.pinned ? 'feed.unpin' : 'feed.pin')}
                    </Button>
                </div>
            )}
            {historyPrivate && (
                <p className="muted label-icon">
                    <AppIcon name="hide" />
                    {t('feed.private_mode')}
                </p>
            )}
            {narrowing || action.running === 'day' ? (
                <Skeleton shape="post" />
            ) : posts === undefined || (unfiltered && rescued) ? (
                <FeedFailed onRead={() => setUnfiltered(false)} />
            ) : (
                <FeedBody
                    // Another slice, day or starting card is another list, with nothing carried over.
                    key={slice.key}
                    tab={tab}
                    filters={filters}
                    window={slice}
                    posts={posts}
                    linked={linked}
                    zone={zone}
                    days={tab === 'set' || order === 'newest'}
                    ordered={tab !== 'set' && order !== 'newest'}
                    keys={keys}
                    display={display}
                    silent={historyPrivate}
                    sessionLimit={sessionLimit}
                    onNewest={newest}
                    refreshing={action.running === 'refresh'}
                    onTabs={setGained}
                    empty={
                        <EmptyState
                            icon={emptyIcons[posts.empty ?? 'quiet']}
                            title={t(`feed.empty_${posts.empty ?? 'quiet'}_title`)}
                            text={t(
                                open && posts.empty === 'no_sources'
                                    ? 'feedsets.sources_none'
                                    : `feed.empty_${posts.empty ?? 'quiet'}_text`,
                            )}
                        >
                            {posts.empty === 'filtered' && narrowed ? (
                                <Button type="button" variant="secondary" icon="clear" onClick={() => apply({})}>
                                    {t('filter.reset')}
                                </Button>
                            ) : (
                                <Link
                                    href={open ? `/feed/sets/${open.id}` : '/feed/sources'}
                                    className={`${buttonClass('secondary')} mt-4`}
                                >
                                    <AppIcon name="rss" />
                                    {t(open ? 'feedsets.manage' : 'feed.sources')}
                                </Link>
                            )}
                        </EmptyState>
                    }
                />
            )}
            <ToTop />
        </>
    );
}

Feed.layout = inApp<{ display: FeedDisplay }>(({ display }, t) => ({
    title: t('nav.home'),
    endless: true,
    mainClass:
        display.layout === 'columns' || display.layout === 'grid'
            ? 'feed-broad'
            : display.textWidth === 'wide'
              ? 'feed-wide'
              : '',
}));
