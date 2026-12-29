import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Button, ErrorText } from '../ui';
import { When } from '../When';
import { scheduleProblem } from './problems';
import { ScheduleDialog, type Planned } from './ScheduleDialog';

/** When a scheduled post goes out, and what its author can do about it. */
export function ScheduledActions({ post, version, planned }: { post: string; version: number; planned: Planned }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'release' | 'unschedule'>();
    const [asking, setAsking] = useState<'move' | 'release' | null>(null);
    // Errors are shared by the page; only the post that asked shows them.
    const [refused, setRefused] = useState(false);

    return (
        <div className="form-stack">
            <p className="label-icon">
                <AppIcon name="calendar" />
                <span>
                    <When text="schedule.goes_out" at={planned.at} time />
                </span>
            </p>
            <p className="muted break-words">
                {t('schedule.planned_as', { date: planned.date, time: planned.time, zone: planned.zone })}
            </p>
            {planned.problem && (
                <p className="status status-warn">
                    <AppIcon name="error" />
                    {t(scheduleProblem(planned.problem))}
                </p>
            )}
            <div className="flex flex-wrap gap-2">
                <Button type="button" variant="secondary" icon="clock" onClick={() => setAsking('move')}>
                    {t('schedule.move')}
                </Button>
                <Button type="button" variant="secondary" icon="send" onClick={() => setAsking('release')}>
                    {t('schedule.release')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="undo"
                    busy={action.running === 'unschedule'}
                    onClick={() =>
                        router.delete(`/posts/${post}/schedule`, action.track('unschedule', { preserveScroll: true }))
                    }
                >
                    {t('schedule.unschedule')}
                </Button>
            </div>
            <ErrorText>{refused ? errors.publication : undefined}</ErrorText>
            <ScheduleDialog
                open={asking === 'move'}
                post={post}
                version={version}
                planned={planned}
                onClose={() => setAsking(null)}
            />
            <ConfirmDialog
                open={asking === 'release'}
                title={t('schedule.release_title')}
                text={t('schedule.release_text')}
                confirmLabel={t('schedule.release')}
                icon="send"
                variant="primary"
                busy={action.running === 'release'}
                onConfirm={() => {
                    setRefused(false);
                    router.post(
                        `/posts/${post}/publication`,
                        {},
                        action.track('release', {
                            preserveScroll: true,
                            preserveState: true,
                            onError: () => setRefused(true),
                            onFinish: () => setAsking(null),
                        }),
                    );
                }}
                onClose={() => setAsking(null)}
            />
        </div>
    );
}
