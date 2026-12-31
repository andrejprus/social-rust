import { InfiniteScroll, Link, router, usePage, useRemember } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Form } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { ErrorState } from '../../components/States';
import { Avatar, Button, buttonClass, EmptyState, Field } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

interface Entry {
    id: string;
    excerpt: string;
    author: PersonSummary;
    shownAt: string;
    publishedAt: string | null;
}

interface Props {
    /** Absent where reading it failed. */
    entries?: { data: Entry[] };
    q: string;
    private: boolean;
    days: number;
}

export default function History({ entries, q, private: hidden, days }: Props) {
    const t = useT();
    const action = useAction<'search'>();
    const [words, setWords] = useRemember(q, 'feed-history-words');
    const [removed, setRemoved] = useState<string[]>([]);
    const [removing, setRemoving] = useState<string | null>(null);
    const [refused, setRefused] = useState(false);
    const rescued = usePage().rescuedProps?.includes('entries');
    const failed = rescued || refused;
    const shown = entries?.data.filter((entry) => !removed.includes(entry.id)) ?? [];
    const search = () =>
        router.get(
            '/feed/history',
            words.trim() ? { q: words.trim() } : {},
            action.track('search', { only: ['entries', 'q'], reset: ['entries'], preserveState: true }),
        );
    const remove = (id: string) => {
        const failure = () => toast('feed.history_remove_failed', 'error');
        setRemoving(id);
        sendJson('DELETE', `/feed/history/${id}`, {})
            .then(({ status }) => {
                if (status !== 200) return failure();
                // The row goes with the focus in it: its neighbour takes over.
                const row = document.querySelector(`[data-entry="${id}"]`);
                let next = (row?.nextElementSibling ?? row?.previousElementSibling) as HTMLElement | null;
                if (!next) {
                    next = document.querySelector<HTMLElement>('main h1');
                    if (next) next.tabIndex = -1;
                }
                next?.focus();
                setRemoved((held) => [...held, id]);
                toast('feed.history_removed');
            })
            .catch(failure)
            .finally(() => setRemoving(null));
    };

    return (
        <>
            <header className="flex flex-wrap items-center gap-2">
                <h1 className="title-page">{t('feed.history')}</h1>
                <Link href="/feed" className={`${buttonClass('secondary')} ml-auto`}>
                    <AppIcon name="feed" />
                    {t('nav.home')}
                </Link>
            </header>
            <p className="muted">
                {hidden
                    ? t('feed.history_private')
                    : days
                      ? t('feed.history_kept', { count: days })
                      : t('feed.history_kept_forever')}{' '}
                <Link href="/settings/feed" className="link">
                    {t('feed.history_change')}
                </Link>
            </p>
            <div className="card-body">
                <Form
                    title={t('feed.history_search')}
                    icon="search"
                    role="search"
                    level={2}
                    method="get"
                    onSubmit={search}
                >
                    <Field
                        label={t('feed.history_words')}
                        icon="search"
                        type="search"
                        name="q"
                        autoComplete="off"
                        maxLength={100}
                        value={words}
                        onChange={(event) => setWords(event.target.value)}
                    />
                    <Button icon="search" busy={action.running === 'search'}>
                        {t('feed.history_find')}
                    </Button>
                </Form>
            </div>
            {action.running === 'search' ? (
                <Skeleton shape="list" />
            ) : entries === undefined ? (
                <ErrorState
                    text={t('feed.history_failed')}
                    onRetry={() => router.reload({ only: ['entries'], reset: ['entries'] })}
                />
            ) : entries.data.length === 0 ? (
                <EmptyState
                    icon={q ? 'search' : 'history'}
                    title={t(q ? 'feed.history_none_title' : 'feed.history_empty_title')}
                    text={t(q ? 'feed.history_none_text' : 'feed.history_empty_text')}
                />
            ) : (
                <InfiniteScroll
                    data="entries"
                    manual
                    preserveUrl
                    onlyNext
                    params={{
                        onStart: () => setRefused(false),
                        onHttpException: () => setRefused(true),
                        onNetworkError: () => setRefused(true),
                    }}
                    next={({ fetch, hasMore, loading }) => (
                        <div className="form-stack">
                            {loading && <Skeleton shape="list" />}
                            {failed && !loading && (
                                <p role="alert" className="pending field-error">
                                    <AppIcon name="error" />
                                    <span>{t('feed.more_failed')}</span>
                                </p>
                            )}
                            {hasMore && (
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
                            )}
                        </div>
                    )}
                >
                    {shown.length === 0 ? (
                        <EmptyState
                            icon="history"
                            title={t('feed.history_empty_title')}
                            text={t('feed.history_empty_text')}
                        />
                    ) : (
                        <ul className="rows card-body">
                            {shown.map((entry) => (
                                <li key={entry.id} data-entry={entry.id} tabIndex={-1} className="row flex-wrap">
                                    <Avatar user={entry.author} className="avatar-small" />
                                    <div className="min-w-0 flex-1">
                                        <Link href={`/posts/${entry.id}`} className="link break-words">
                                            {entry.excerpt || t('posts.open')}
                                        </Link>
                                        <p className="muted break-words">
                                            {t('feed.history_by', { name: entry.author.name })}
                                            {' · '}
                                            <When text="feed.history_shown" at={entry.shownAt} time />
                                        </p>
                                    </div>
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="clear"
                                        busy={removing === entry.id}
                                        aria-label={t('feed.history_remove_label', { name: entry.author.name })}
                                        onClick={() => remove(entry.id)}
                                    >
                                        {t('feed.history_remove')}
                                    </Button>
                                </li>
                            ))}
                        </ul>
                    )}
                </InfiniteScroll>
            )}
        </>
    );
}

History.layout = inApp((_, t) => ({ title: t('feed.history') }));
