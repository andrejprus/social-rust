import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { CircleMark } from '../components/CircleMark';
import { useT, type Key } from '../lib/i18n';
import { pathOf } from '../lib/nav';
import type { CircleSummary } from '../types';
import AppLayout from './AppLayout';

const screens: { path: string; label: Key; icon: IconName }[] = [
    { path: '/friends', label: 'friends.all', icon: 'friends' },
    { path: '/friends/requests', label: 'friends.requests', icon: 'user-plus' },
    { path: '/circles', label: 'nav.circles', icon: 'circles' },
    { path: '/following', label: 'nav.following', icon: 'rss' },
    { path: '/starter-sets', label: 'nav.starter_sets', icon: 'star' },
    { path: '/settings/friends', label: 'friends.settings', icon: 'settings' },
];

/** The screen at `path`, or the one it hangs under. */
function current(screen: string, path: string) {
    if (path === screen) return 'page';
    // Requests and one friend both sit under the friend list; only the latter counts for it.
    const below = screen === '/friends' ? /^\/friends\/\d+$/.test(path) : path.startsWith(`${screen}/`);

    return below ? true : undefined;
}

/** The screens about friends, side by side, with the circles kept at hand above them. */
export default function FriendsLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { url, props } = usePage<{ pinned?: CircleSummary[] }>();
    const pinned = props.pinned ?? [];

    return (
        <AppLayout title={title} sidebars={false}>
            <h1 className="title-page">{title}</h1>
            {pinned.length > 0 && (
                <ul className="chips" aria-label={t('circles.quick_access')}>
                    {pinned.map((circle) => (
                        <li key={circle.id}>
                            <Link href={`/circles/${circle.id}`} className="btn btn-secondary chip">
                                <CircleMark color={circle.color} symbol={circle.symbol} />
                                {circle.name}
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
            <div className="settings-grid">
                <nav aria-label={t('nav.friends')} className="settings-nav">
                    {screens.map((screen) => (
                        <Link
                            key={screen.path}
                            href={screen.path}
                            aria-current={current(screen.path, pathOf(url))}
                            className="settings-link"
                        >
                            <AppIcon name={screen.icon} />
                            {t(screen.label)}
                        </Link>
                    ))}
                </nav>
                <div className="min-w-0 space-y-4" data-fade-panel>
                    {children}
                </div>
            </div>
        </AppLayout>
    );
}
