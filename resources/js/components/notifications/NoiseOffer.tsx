import { router } from '@inertiajs/react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Button } from '../ui';

/** Offers to switch off a type that arrives in quantity and is hardly read. */
export function NoiseOffer({ topic }: { topic: string | null }) {
    const t = useT();
    const action = useAction<'mute' | 'keep'>();
    if (!topic) return null;
    const answer = (mute: boolean) =>
        router.put(
            '/settings/notifications/noise',
            { topic, mute },
            action.track(mute ? 'mute' : 'keep', { preserveScroll: true }),
        );

    return (
        <div className="alert-info" role="status">
            <AppIcon name="mute" />
            <span>{t('notification.noisy', { topic: t(`notification.topic_${topic}` as Key) })}</span>
            <Button
                type="button"
                variant="secondary"
                icon="mute"
                busy={action.running === 'mute'}
                onClick={() => answer(true)}
            >
                {t('notification.noisy_mute')}
            </Button>
            <Button
                type="button"
                variant="secondary"
                icon="check"
                busy={action.running === 'keep'}
                onClick={() => answer(false)}
            >
                {t('notification.noisy_keep')}
            </Button>
        </div>
    );
}
