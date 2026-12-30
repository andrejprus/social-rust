import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Menu, type MenuItem } from '../Menu';
import { Button, buttonClass } from '../ui';
import { When } from '../When';
import { iconOfKind, sentence, type NotificationRow } from './types';

/** What can be done with one row, decided by the page that holds the lists. */
export interface Acts {
    read: (row: NotificationRow, read: boolean) => void;
    pin: (row: NotificationRow, pinned: boolean) => void;
    remove: (row: NotificationRow) => void;
    snooze: (row: NotificationRow, minutes: number) => void;
    snoozeUntil: (row: NotificationRow) => void;
    unsnooze: (row: NotificationRow) => void;
    why: (row: NotificationRow) => void;
    mute: (row: NotificationRow) => void;
}

const HOUR = 60;
const DAY = 24 * HOUR;

export function NotificationCard({ row, acts }: { row: NotificationRow; acts: Acts }) {
    const t = useT();
    const action = useAction<'accept' | 'decline'>();
    const [answered, setAnswered] = useState(false);
    const decide = (decision: 'accept' | 'decline') =>
        router.post(
            `/notifications/${row.id}/decision`,
            { decision },
            action.track(decision, { preserveScroll: true, preserveState: true, onSuccess: () => setAnswered(true) }),
        );

    const menu: MenuItem[] = [
        {
            label: t(row.unread ? 'notification.mark_read' : 'notification.mark_unread'),
            icon: row.unread ? 'check' : 'mail',
            onSelect: () => acts.read(row, row.unread),
        },
        {
            label: t(row.pinned ? 'notification.unpin' : 'notification.pin'),
            icon: row.pinned ? 'unpin' : 'pin',
            onSelect: () => acts.pin(row, !row.pinned),
        },
        ...(row.snoozedUntil
            ? [{ label: t('notification.unsnooze'), icon: 'undo' as const, onSelect: () => acts.unsnooze(row) }]
            : [
                  {
                      label: t('notification.snooze_hour'),
                      icon: 'clock' as const,
                      onSelect: () => acts.snooze(row, HOUR),
                  },
                  {
                      label: t('notification.snooze_day'),
                      icon: 'clock' as const,
                      onSelect: () => acts.snooze(row, DAY),
                  },
                  {
                      label: t('notification.snooze_date'),
                      icon: 'calendar' as const,
                      onSelect: () => acts.snoozeUntil(row),
                  },
              ]),
        { label: t('notification.why'), icon: 'about', onSelect: () => acts.why(row) },
        ...(row.group
            ? [{ label: t('notification.related'), icon: 'list' as const, href: `/notifications?group=${row.group}` }]
            : []),
        // Nobody is named on a reply written without a name, so nobody can be muted from it.
        ...(row.actor
            ? [{ label: t('notification.mute_person'), icon: 'mute' as const, onSelect: () => acts.mute(row) }]
            : []),
        { label: t('notification.delete'), icon: 'delete', onSelect: () => acts.remove(row) },
    ];

    return (
        <li>
            <article className={`card-body notice ${row.unread ? 'notice-unread' : ''}`}>
                <AppIcon name={row.available ? iconOfKind(row.kind) : 'forbidden'} />
                <div className="min-w-0 flex-1 space-y-1">
                    <p className="notice-title">
                        {row.fresh && row.unread && (
                            <>
                                <span aria-hidden="true" className="feed-dot" />
                                <span className="sr-only">{t('notification.new')}</span>
                            </>
                        )}
                        <span className="break-words">{sentence(t, row)}</span>
                    </p>
                    {row.snippet && <p className="muted break-words">{row.snippet}</p>}
                    <ul className="notice-facts">
                        <li>
                            <When text="notification.at" at={row.occurredAt} time />
                        </li>
                        {row.direct && (
                            <li>
                                <AppIcon name="at" size="sm" />
                                {t('notification.for_you')}
                            </li>
                        )}
                        {row.important && (
                            <li>
                                <AppIcon name="star" size="sm" />
                                {t('notification.important')}
                            </li>
                        )}
                        {row.deadlineAt && (row.standing === null || row.standing === 'open') && (
                            <li>
                                <AppIcon name="clock" size="sm" />
                                <When text="notification.due" at={row.deadlineAt} time />
                            </li>
                        )}
                        {row.snoozedUntil && (
                            <li>
                                <AppIcon name="clock" size="sm" />
                                <When text="notification.hidden_until" at={row.snoozedUntil} time />
                            </li>
                        )}
                        {row.standing && row.standing !== 'open' && (
                            <li>
                                <AppIcon name="done" size="sm" />
                                {t(`notification.standing_${row.standing}` as Key)}
                            </li>
                        )}
                    </ul>
                    <div className="flex flex-wrap items-center gap-2">
                        {row.standing === 'open' && !answered && (
                            <>
                                <Button
                                    type="button"
                                    icon="check"
                                    busy={action.running === 'accept'}
                                    onClick={() => decide('accept')}
                                >
                                    {t('notification.accept')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    busy={action.running === 'decline'}
                                    onClick={() => decide('decline')}
                                >
                                    {t('notification.decline')}
                                </Button>
                            </>
                        )}
                        {row.available && (
                            <Link href={`/notifications/${row.id}/open`} className={buttonClass('secondary')}>
                                <AppIcon name="forward" />
                                {t('notification.open')}
                            </Link>
                        )}
                    </div>
                </div>
                <Menu label={t('notification.actions')} icon="more" triggerClass="btn-round" items={menu} />
            </article>
        </li>
    );
}
