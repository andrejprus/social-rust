import { router, usePage } from '@inertiajs/react';

import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import { toast } from '../lib/toast';
import type { FollowState, Relationship } from '../types';
import { AppIcon } from './AppIcon';
import { Button, ErrorText } from './ui';

/** Follow, ask to follow, or stop. Every refusal reads the same. */
export function FollowActions({
    id,
    name,
    state,
    atOnce,
}: {
    id: number;
    name: string;
    state: FollowState;
    atOnce: boolean;
}) {
    const t = useT();
    const action = useAction();
    const errors = usePage().props.errors;
    const options = action.track('follow', {
        preserveScroll: true,
        preserveState: true,
        onError: () => toast('follow.failed', 'error'),
    });
    const busy = action.running === 'follow';
    // The button answers at once; a refusal brings the old one back.
    const showing = (follow: FollowState) =>
        router.optimistic<{ relationship: Relationship }>((props) => ({
            relationship: { ...props.relationship, follow },
        }));
    const start = () => showing(atOnce ? 'active' : 'pending').post('/following', { author: id }, options);
    const stop = () => showing('none').delete(`/following/${id}`, options);

    return (
        <div className="flex flex-col gap-1">
            {state === 'none' && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="rss"
                    busy={busy}
                    aria-label={t('follow.follow_label', { name })}
                    onClick={start}
                >
                    {t('follow.follow')}
                </Button>
            )}
            {state === 'pending' && (
                <Button type="button" variant="secondary" icon="clear" busy={busy} onClick={stop}>
                    {t('follow.withdraw')}
                </Button>
            )}
            {state === 'active' && (
                <Button type="button" variant="secondary" icon="forbidden" busy={busy} onClick={stop}>
                    {t('follow.unfollow')}
                </Button>
            )}
            {state === 'unavailable' && (
                <p className="muted label-icon">
                    <AppIcon name="lock" />
                    {t('follow.closed')}
                </p>
            )}
            <ErrorText>{errors.follow}</ErrorText>
        </div>
    );
}
