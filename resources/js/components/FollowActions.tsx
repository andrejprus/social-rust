import { router, usePage } from '@inertiajs/react';

import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import type { FollowState } from '../types';
import { AppIcon } from './AppIcon';
import { Button, ErrorText } from './ui';

/** Follow, ask to follow, or stop. Every refusal reads the same. */
export function FollowActions({ id, name, state }: { id: number; name: string; state: FollowState }) {
    const t = useT();
    const action = useAction();
    const errors = usePage().props.errors;
    const options = action.track('follow', { preserveScroll: true, preserveState: true });
    const busy = action.running === 'follow';
    const stop = () => router.delete(`/following/${id}`, options);

    return (
        <div className="flex flex-col gap-1">
            {state === 'none' && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="rss"
                    busy={busy}
                    aria-label={t('follow.follow_label', { name })}
                    onClick={() => router.post('/following', { author: id }, options)}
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
