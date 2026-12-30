import { InfiniteScroll, router, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { Skeleton } from './Loading';
import { ErrorState } from './States';
import { Button } from './ui';

/**
 * Counts how often the server sent the list from its start again, over one the reader had
 * already made longer or one that now ends elsewhere. What comes next is then counted anew:
 * going on from the old place would skip rows.
 */
function useBeginnings(name: string) {
    const meta = usePage().scrollProps?.[name];
    const [seen, setSeen] = useState({ current: meta?.currentPage, next: meta?.nextPage, count: 0 });

    if (meta && (meta.currentPage !== seen.current || meta.nextPage !== seen.next)) {
        const anew = meta.currentPage === 1;
        setSeen({ current: meta.currentPage, next: meta.nextPage, count: seen.count + (anew ? 1 : 0) });
    }

    return { key: seen.count, more: meta?.nextPage != null };
}

/** A list that goes on when the reader asks for it, stretch by stretch. */
export function GrowingList<Item>({
    name,
    items,
    shape = 'list',
    empty,
    children,
}: {
    /** The page prop that holds the list. */
    name: string;
    /** Absent where reading the list failed. */
    items: Item[] | undefined;
    shape?: 'list' | 'post';
    empty: ReactNode;
    children: (items: Item[]) => ReactNode;
}) {
    const t = useT();
    const { key, more } = useBeginnings(name);
    const rescued = usePage().rescuedProps?.includes(name);
    const [retrying, setRetrying] = useState(false);

    if (retrying) return <Skeleton shape={shape} />;

    if (items === undefined) {
        return (
            <ErrorState
                text={t('pagination.load_failed')}
                onRetry={() =>
                    router.reload({
                        only: [name],
                        reset: [name],
                        onStart: () => setRetrying(true),
                        onFinish: () => setRetrying(false),
                    })
                }
            />
        );
    }

    // Rows can be left out on the way, so only a list with nothing to follow is empty.
    if (items.length === 0 && !more) return empty;

    return (
        <InfiniteScroll
            key={key}
            data={name}
            manual
            preserveUrl
            onlyNext
            next={({ fetch, hasMore, loading, failed }) => {
                const broken = failed || rescued;

                return (
                    <div className="form-stack">
                        {loading && <Skeleton shape={shape} />}
                        {broken && !loading && (
                            <p role="alert" className="pending field-error">
                                <AppIcon name="error" />
                                <span>{t('pagination.more_failed')}</span>
                            </p>
                        )}
                        {hasMore && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon={broken ? 'refresh' : 'expand'}
                                busy={loading}
                                className="w-full"
                                onClick={fetch}
                            >
                                {t(broken ? 'state.retry' : 'pagination.show_more')}
                            </Button>
                        )}
                    </div>
                );
            }}
        >
            {items.length > 0 && children(items)}
        </InfiniteScroll>
    );
}
