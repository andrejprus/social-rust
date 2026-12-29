import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { useT, type Key } from '../lib/i18n';
import AppLayout from './AppLayout';

const links: { href: string; label: Key; icon: IconName }[] = [
    { href: '/settings/profile', icon: 'user', label: 'settings.profile' },
    { href: '/settings/name', icon: 'at', label: 'settings.name' },
    { href: '/settings/privacy', icon: 'lock', label: 'settings.privacy' },
    { href: '/settings/security', icon: 'key', label: 'settings.security' },
    { href: '/settings/two-factor', icon: 'shield', label: 'settings.two_factor' },
    { href: '/settings/delete-account', icon: 'delete', label: 'settings.delete_account' },
];

export default function SettingsLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { url } = usePage();

    return (
        <AppLayout title={title} sidebars={false}>
            <h1 className="title-page">{t('settings.title')}</h1>
            <div className="settings-grid">
                <nav aria-label={t('settings.title')} className="settings-nav">
                    {links.map((link) => (
                        <Link
                            key={link.href}
                            href={link.href}
                            aria-current={url.split('?')[0] === link.href ? 'page' : undefined}
                            className="settings-link"
                        >
                            <AppIcon name={link.icon} />
                            {t(link.label)}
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
