import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { useT, type Key } from '../lib/i18n';
import { pathOf } from '../lib/nav';
import AppLayout from './AppLayout';

const screens: { path: string; label: Key; icon: IconName }[] = [
    { path: '/friends', label: 'friends.all', icon: 'friends' },
    { path: '/friends/requests', label: 'friends.requests', icon: 'user-plus' },
    { path: '/settings/friends', label: 'friends.settings', icon: 'settings' },
];

/** The screens about friends, side by side. */
export default function FriendsLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { url } = usePage();

    return (
        <AppLayout title={title} sidebars={false}>
            <h1 className="title-page">{title}</h1>
            <div className="settings-grid">
                <nav aria-label={t('nav.friends')} className="settings-nav">
                    {screens.map((screen) => (
                        <Link
                            key={screen.path}
                            href={screen.path}
                            aria-current={pathOf(url) === screen.path ? 'page' : undefined}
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
