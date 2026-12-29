import { InfiniteScroll, router, usePage } from '@inertiajs/react';
import { Fragment, useState } from 'react';

import { useT } from '../../lib/i18n';
import { useSeen } from '../../lib/seen';
import { AppIcon } from '../AppIcon';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Button } from '../ui';
import { FeedCard } from './FeedCard';
import type { FeedItem } from './types';

/** The posts of a feed, a page at a time and only when the reader asks. */
export function FeedList({ items }: { items: FeedItem[] }) {
    const t = useT();
    const list = useSeen(items.map((item) => item.id).join(' '));
    const [refused, setRefused] = useState(false);
    // A page the server could not read comes back without the posts, named as rescued.
    const failed = usePage().rescuedProps?.includes('posts') || refused;

    return (
        <InfiniteScroll
            data="posts"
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
                    {loading && <Skeleton shape="post" />}
                    {failed && !loading && (
                        <p role="alert" className="pending field-error">
                            <AppIcon name="error" />
                            <span>{t('feed.more_failed')}</span>
                        </p>
                    )}
                    {hasMore ? (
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
                        <p className="muted label-icon justify-center">
                            <AppIcon name="done" />
                            {t('feed.end')}
                        </p>
                    )}
                </div>
            )}
        >
            <div ref={list} role="feed" aria-label={t('feed.posts')} className="form-stack">
                {items.map((item, index) => (
                    <Fragment key={item.id}>
                        {index > 0 && items[index - 1].newSinceVisit && !item.newSinceVisit && (
                            <p className="feed-boundary">
                                <AppIcon name="clock" />
                                {t('feed.last_visit_here')}
                            </p>
                        )}
                        <FeedCard item={item} />
                    </Fragment>
                ))}
            </div>
        </InfiniteScroll>
    );
}

/** The list could not be read at all: not the same as a feed with nothing in it. */
export function FeedFailed({ onRead }: { onRead?: () => void }) {
    const t = useT();

    return (
        <ErrorState
            text={t('feed.failed')}
            onRetry={() => router.reload({ only: ['posts'], reset: ['posts'], onSuccess: onRead })}
        />
    );
}
