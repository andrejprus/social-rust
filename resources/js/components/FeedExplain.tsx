import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { Dialog } from './Dialog';
import { orderIcons, type FeedOrder } from './feed/types';
import { Skeleton } from './Loading';
import { ErrorState } from './States';
import { When } from './When';

export interface Explanation {
    order: FeedOrder;
    position: number;
    byTime: number;
    source: 'own' | 'followed' | 'topic' | 'friend' | 'set';
    favourite: boolean;
    weights: { name: 'favourites' | 'long_texts' | 'external_links' | 'old_decay'; hours: number; applied: boolean }[];
    ageing: number;
    moved: ('spacing' | 'topic' | 'share' | 'new_author' | 'rare')[];
    /** What raised it above its time, never who. */
    bumpedBy: 'friend_reply' | 'discussion' | null;
    editedAt: string | null;
}

const sourceIcons: Record<Explanation['source'], IconName> = {
    own: 'user',
    followed: 'rss',
    topic: 'list',
    friend: 'friends',
    set: 'list',
};

type State = { state: 'loading' } | { state: 'failed' } | { state: 'done'; found: Explanation };

/** Why one post stands where it does, asked of the server with the reader's rights of now. */
export function FeedExplain({ post, query, onClose }: { post: string | null; query: string; onClose: () => void }) {
    const t = useT();

    return (
        <Dialog open={post !== null} title={t('feed.why')} onClose={onClose}>
            {post !== null && <Reason key={post} url={`/feed/explain/${post}?${query}`} />}
        </Dialog>
    );
}

function Reason({ url }: { url: string }) {
    const t = useT();
    const [asked, setAsked] = useState<State>({ state: 'loading' });
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        const control = new AbortController();
        setAsked({ state: 'loading' });
        fetch(url, { credentials: 'same-origin', headers: { Accept: 'application/json' }, signal: control.signal })
            .then(async (answer) => {
                if (!answer.ok) throw new Error(String(answer.status));
                setAsked({ state: 'done', found: (await answer.json()) as Explanation });
            })
            .catch(() => {
                if (!control.signal.aborted) setAsked({ state: 'failed' });
            });

        return () => control.abort();
    }, [url, attempt]);

    if (asked.state !== 'done') {
        return asked.state === 'loading' ? (
            <Skeleton shape="list" />
        ) : (
            <ErrorState text={t('feed.why_failed')} onRetry={() => setAttempt(attempt + 1)} />
        );
    }

    const { found } = asked;

    return (
        <ul className="form-stack">
            <li className="label-icon">
                <AppIcon name={orderIcons[found.order]} />
                {t(`feed.order_${found.order}`)}
            </li>
            <li className="label-icon">
                <AppIcon name="list-numbers" />
                {t('feed.why_place', { position: found.position, time: found.byTime })}
            </li>
            <li className="label-icon">
                <AppIcon name={sourceIcons[found.source]} />
                {t(`feed.why_source_${found.source}`)}
            </li>
            {found.favourite && (
                <li className="label-icon">
                    <AppIcon name="star" />
                    {t('feed.favourite')}
                </li>
            )}
            {found.weights.map((weight) => (
                <li key={weight.name} className="label-icon">
                    <AppIcon name={weight.applied ? 'done' : 'clear'} />
                    {t(weight.applied ? 'feed.why_weight_applied' : 'feed.why_weight_idle', {
                        factor: t(`feed.factor_${weight.name}`),
                        hours: weight.hours > 0 ? `+${weight.hours}` : weight.hours,
                    })}
                </li>
            ))}
            <li className="label-icon">
                <AppIcon name="history" />
                {t('feed.why_ageing', { times: found.ageing })}
            </li>
            {found.moved.map((why) => (
                <li key={why} className="label-icon">
                    <AppIcon name="move" />
                    {t(`feed.why_moved_${why}`)}
                </li>
            ))}
            <li className={found.bumpedBy ? 'label-icon' : 'muted label-icon'}>
                <AppIcon name={found.bumpedBy ? 'reply' : 'about'} />
                {t(found.bumpedBy ? `feed.why_bumped_${found.bumpedBy}` : 'feed.why_no_bump')}
            </li>
            {found.editedAt && (
                <li className="muted">
                    <When text="feed.why_edited" at={found.editedAt} />
                </li>
            )}
        </ul>
    );
}
