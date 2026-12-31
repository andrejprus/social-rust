import { InfiniteScroll, Link, router, usePage, useRemember } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../components/AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from '../components/FilterPanel';
import { Form } from '../components/Form';
import { filled, LiveCount } from '../components/LiveCount';
import { Skeleton } from '../components/Loading';
import { ErrorState } from '../components/States';
import { Button, EmptyState, Field } from '../components/ui';
import { When } from '../components/When';
import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import { inApp } from '../layouts/frames';

interface Found {
    id: number;
    excerpt: string;
    /** Nothing for an anonymous reply. */
    name: string | null;
    post: string;
    postExcerpt: string;
    postAuthor: string;
    createdAt: string;
    private: boolean;
    question: boolean;
    solved: boolean;
}

interface Filters {
    post: string;
    root: string;
    by: string;
    replies: string;
    visibility: string;
    only: string;
}

export default function Discussions({
    entries,
    filters,
}: {
    /** Absent where reading it failed. */
    entries?: { data: Found[] };
    filters: Filters;
}) {
    const t = useT();
    const action = useAction<'list' | 'search'>();
    const [handle, setHandle] = useRemember(filters.by, 'discussion-writer');
    const [refused, setRefused] = useState(false);
    const failed = usePage().rescuedProps?.includes('entries') || refused;
    const narrowed = Object.values(filters).some(Boolean);
    const show = (name: 'list' | 'search', values: FilterValues) =>
        router.get(
            '/discussions',
            filled(values),
            action.track(name, { only: ['entries', 'filters'], reset: ['entries'], preserveState: true }),
        );

    // A post, a branch or a writer comes from a link; here they can only be taken off.
    const held = (name: 'post' | 'root' | 'by', label: string, chosen: string): FilterField => ({
        name,
        label,
        icon: name === 'by' ? 'user' : name === 'post' ? 'posts' : 'reply',
        options: [
            { value: '', label: t('discussions.any'), icon: 'everyone' },
            ...(filters[name] ? [{ value: filters[name], label: chosen, icon: 'check' as const }] : []),
        ],
    });
    const fields: FilterField[] = [
        {
            name: 'only',
            label: t('discussions.only'),
            icon: 'filter',
            options: [
                { value: '', label: t('discussions.any'), icon: 'everyone' },
                { value: 'questions', label: t('discussions.only_questions'), icon: 'unknown' },
                { value: 'unanswered_by_author', label: t('discussions.only_unanswered'), icon: 'pending' },
                { value: 'links', label: t('discussions.only_links'), icon: 'link' },
                { value: 'mentions', label: t('discussions.only_mentions'), icon: 'at' },
                { value: 'after_edit', label: t('discussions.only_after_edit'), icon: 'edit' },
                { value: 'followed', label: t('discussions.only_followed'), icon: 'follow' },
            ],
        },
        {
            name: 'replies',
            label: t('discussions.replies'),
            icon: 'reply',
            options: [
                { value: '', label: t('discussions.any'), icon: 'everyone' },
                { value: 'mine', label: t('discussions.replies_mine'), icon: 'user' },
                { value: 'to_me', label: t('discussions.replies_to_me'), icon: 'at' },
                { value: 'unanswered', label: t('discussions.replies_unanswered'), icon: 'pending' },
            ],
        },
        {
            name: 'visibility',
            label: t('discussions.visibility'),
            icon: 'lock',
            options: [
                { value: '', label: t('discussions.any'), icon: 'everyone' },
                { value: 'thread', label: t('discussions.visibility_thread'), icon: 'everyone' },
                { value: 'post_author', label: t('discussions.visibility_private'), icon: 'lock' },
            ],
        },
        held('post', t('discussions.post'), t('discussions.one_post')),
        held('root', t('discussions.branch'), t('discussions.one_branch')),
        held('by', t('discussions.writer'), `@${filters.by.replace(/^@/, '')}`),
    ];

    return (
        <>
            <header className="flex flex-wrap items-center gap-2">
                <h1 className="title-page">{t('nav.discussions')}</h1>
            </header>
            <p className="muted">{t('discussions.intro')}</p>
            <div className="card-body">
                <Form
                    title={t('discussions.search')}
                    icon="search"
                    role="search"
                    method="get"
                    level={2}
                    onSubmit={() => show('search', { ...filters, by: handle.trim().replace(/^@/, '') })}
                >
                    <Field
                        label={t('discussions.handle')}
                        icon="at"
                        type="search"
                        name="by"
                        autoComplete="off"
                        maxLength={64}
                        value={handle}
                        onChange={(event) => setHandle(event.target.value)}
                    />
                    <Button icon="search" busy={action.running === 'search'}>
                        {t('search.submit')}
                    </Button>
                </Form>
            </div>
            <FilterPanel
                fields={fields}
                value={{ ...filters }}
                status={(values) => <LiveCount url="/discussions/count" values={values} />}
                busy={action.running === 'list'}
                onApply={(values) => {
                    setHandle(values.by ?? '');
                    show('list', values);
                }}
            />
            {action.running !== null ? (
                <Skeleton shape="list" />
            ) : entries === undefined ? (
                <ErrorState
                    text={t('discussions.failed')}
                    onRetry={() => router.reload({ only: ['entries'], reset: ['entries'] })}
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
                    {entries.data.length === 0 ? (
                        <EmptyState
                            icon={narrowed ? 'search' : 'discussions'}
                            title={t(narrowed ? 'discussions.none_title' : 'discussions.empty_title')}
                            text={t(narrowed ? 'discussions.none_text' : 'discussions.empty_text')}
                        />
                    ) : (
                        <ul className="rows card-body">
                            {entries.data.map((entry) => (
                                <li key={entry.id} className="row flex-wrap">
                                    <div className="min-w-0 flex-1">
                                        <Link href={`/comments/${entry.id}`} className="link break-words">
                                            {entry.excerpt || t('discussions.no_words')}
                                        </Link>
                                        <p className="muted break-words">
                                            {t('discussions.by', {
                                                name: entry.name ?? t('comments.anonymous_name'),
                                                author: entry.postAuthor,
                                            })}
                                            {' · '}
                                            <When text="discussions.said" at={entry.createdAt} time />
                                        </p>
                                        <p className="muted break-words">{entry.postExcerpt}</p>
                                    </div>
                                    {entry.private && (
                                        <span className="status status-quiet label-icon">
                                            <AppIcon name="lock" />
                                            {t('comments.private_mark')}
                                        </span>
                                    )}
                                    {entry.question && (
                                        <span className="status status-quiet">
                                            <AppIcon name="unknown" />
                                            {t(entry.solved ? 'comments.solved' : 'comments.question')}
                                        </span>
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                </InfiniteScroll>
            )}
        </>
    );
}

Discussions.layout = inApp((_, t) => ({ title: t('nav.discussions') }));
