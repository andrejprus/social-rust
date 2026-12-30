import { Link, router } from '@inertiajs/react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { GrowingList } from '../../components/GrowingList';
import { Skeleton } from '../../components/Loading';
import { Button, buttonClass, EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary } from '../../types';
import { inPosts } from '../../layouts/frames';

export type MentionView = 'waiting' | 'mentioned' | 'sent';

export interface MentionEntry {
    id: number;
    post: string;
    key: string;
    excerpt: string;
    /** The author of the post; in one's own requests, the person asked. */
    person: PersonSummary;
    publishedAt: string | null;
}

const views: { view: MentionView; icon: IconName }[] = [
    { view: 'waiting', icon: 'pending' },
    { view: 'mentioned', icon: 'at' },
    { view: 'sent', icon: 'send' },
];

export default function Mentions({
    view,
    entries,
    waiting,
}: {
    view: MentionView;
    /** Absent where reading it failed. */
    entries?: { data: MentionEntry[] };
    waiting: number;
}) {
    const t = useT();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const address = (entry: MentionEntry) => `/posts/${entry.post}/mentions/${entry.key}/consent`;
    // An answered row leaves the list, which is read from its start again.
    const options = (name: string) =>
        action.track(name, {
            only: ['entries', 'waiting', 'status', 'navigation'],
            reset: ['entries'],
            preserveScroll: true,
        });
    const accept = (entry: MentionEntry) => router.post(address(entry), {}, options(`accept-${entry.id}`));
    const remove = (entry: MentionEntry) => router.delete(address(entry), options(`remove-${entry.id}`));

    return (
        <>
            <nav aria-label={t('posts.mentions')} className="chips">
                {views.map((it) => (
                    <Link
                        key={it.view}
                        href={`/posts/mentions?view=${it.view}`}
                        aria-current={view === it.view ? 'true' : undefined}
                        className="settings-link"
                        {...action.track('list', { preserveScroll: true })}
                    >
                        <AppIcon name={it.icon} />
                        {it.view === 'waiting' && waiting > 0
                            ? t('posts.mentions_waiting_count', { count: waiting })
                            : t(`posts.mentions_${it.view}`)}
                    </Link>
                ))}
            </nav>

            {refreshing ? (
                <Skeleton shape="list" />
            ) : (
                <GrowingList
                    name="entries"
                    items={entries?.data}
                    empty={
                        <EmptyState
                            icon="at"
                            title={t('posts.mentions_empty_title')}
                            text={t(`posts.mentions_empty_${view}`)}
                        />
                    }
                >
                    {(rows) => (
                        <ul className="form-stack">
                            {rows.map((entry) => (
                                <li key={entry.id} className="card-body form-stack">
                                    <h2 className="font-semibold break-words">
                                        {t(view === 'sent' ? 'posts.mention_asked' : 'posts.mention_by', {
                                            name: entry.person.name,
                                        })}
                                    </h2>
                                    <p className="break-words">{entry.excerpt || t('posts.no_words')}</p>
                                    {entry.publishedAt && (
                                        <p className="muted">
                                            <When text="posts.published_on" at={entry.publishedAt} time />
                                        </p>
                                    )}
                                    <div className="flex flex-wrap gap-2">
                                        <Link href={`/posts/${entry.post}`} className={buttonClass('secondary')}>
                                            <AppIcon name="reveal" />
                                            {t('posts.mention_view_post')}
                                        </Link>
                                        {view === 'waiting' && (
                                            <Button
                                                type="button"
                                                icon="check"
                                                busy={action.running === `accept-${entry.id}`}
                                                onClick={() => accept(entry)}
                                            >
                                                {t('posts.mention_accept')}
                                            </Button>
                                        )}
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            icon="clear"
                                            busy={action.running === `remove-${entry.id}`}
                                            onClick={() => remove(entry)}
                                        >
                                            {t(
                                                view === 'waiting'
                                                    ? 'posts.mention_decline'
                                                    : view === 'mentioned'
                                                      ? 'posts.mention_remove'
                                                      : 'posts.mention_cancel',
                                            )}
                                        </Button>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    )}
                </GrowingList>
            )}
        </>
    );
}

Mentions.layout = inPosts((_, t) => t('posts.mentions'));
