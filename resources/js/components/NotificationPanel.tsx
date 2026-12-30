import { Link, router } from '@inertiajs/react';
import { useCallback, useEffect, useState } from 'react';

import { announceInbox } from '../lib/inbox';
import { useT } from '../lib/i18n';
import { closeShown } from '../lib/push';
import { useLookup } from '../lib/lookup';
import { AppIcon } from './AppIcon';
import { Skeleton } from './Loading';
import { iconOfKind, sentence, type NotificationRow } from './notifications/types';
import { ErrorState } from './States';
import { Button, EmptyState } from './ui';

interface Latest {
    asOf: string;
    items: NotificationRow[];
    unread: number;
}

/** The latest events under the bell, read anew each time it is opened. */
export function NotificationPanel() {
    const t = useT();
    const lookup = useLookup();
    const [latest, setLatest] = useState<Latest | 'failed'>();
    const [marking, setMarking] = useState(false);
    const load = useCallback(() => {
        setLatest((known) => (known === 'failed' ? undefined : known));
        lookup.get<Latest>('/notifications/panel').then(setLatest, () => setLatest('failed'));
    }, [lookup]);
    useEffect(load, [load]);

    return (
        <div className="panel">
            <h2 className="title-card">{t('notification.title')}</h2>
            {latest === undefined ? (
                <Skeleton shape="list" />
            ) : latest === 'failed' ? (
                <ErrorState text={t('notification.load_failed')} onRetry={load} />
            ) : latest.items.length === 0 ? (
                <EmptyState icon="notifications" title={t('notification.empty')} text={t('notification.empty_text')} />
            ) : (
                <>
                    <ul>
                        {latest.items.map((row) => (
                            <li key={row.id}>
                                <Link
                                    href={`/notifications/${row.id}/open`}
                                    className={`nav-row notice-row ${row.unread ? 'font-semibold' : ''}`}
                                >
                                    <AppIcon name={row.available ? iconOfKind(row.kind) : 'forbidden'} />
                                    <span className="min-w-0 break-words">
                                        {row.unread && <span className="sr-only">{t('notification.unread')} </span>}
                                        {sentence(t, row)}
                                        {row.snippet && <span className="muted block truncate">{row.snippet}</span>}
                                    </span>
                                </Link>
                            </li>
                        ))}
                    </ul>
                    {latest.unread > 0 && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="check"
                            busy={marking}
                            className="w-full"
                            onClick={() =>
                                router.post(
                                    '/notifications/read-all',
                                    { until: latest.asOf },
                                    {
                                        preserveScroll: true,
                                        preserveState: true,
                                        onStart: () => setMarking(true),
                                        onSuccess: () => {
                                            announceInbox();
                                            closeShown('all');
                                        },
                                        onFinish: () => setMarking(false),
                                    },
                                )
                            }
                        >
                            {t('notification.mark_all')}
                        </Button>
                    )}
                </>
            )}
            <Link href="/notifications" className="link">
                <AppIcon name="forward" />
                {t('notification.open_all')}
            </Link>
        </div>
    );
}
