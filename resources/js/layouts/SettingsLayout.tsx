import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { useT, type Key } from '../lib/i18n';
import AppLayout from './AppLayout';

const links: { href: string; label: Key }[] = [
    { href: '/settings/profile', label: 'settings.profile' },
    { href: '/settings/security', label: 'settings.security' },
    { href: '/settings/two-factor', label: 'settings.two_factor' },
    { href: '/settings/delete-account', label: 'settings.delete_account' },
];

export default function SettingsLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { url } = usePage();

    return (
        <AppLayout title={title} sidebars={false}>
            <h1 className="text-2xl font-bold">{t('settings.title')}</h1>
            <div className="grid items-start gap-4 md:grid-cols-[14rem_minmax(0,1fr)]">
                <nav aria-label={t('settings.title')} className="flex flex-wrap gap-1 md:flex-col">
                    {links.map((link) => (
                        <Link
                            key={link.href}
                            href={link.href}
                            aria-current={url === link.href ? 'page' : undefined}
                            className="flex min-h-11 items-center rounded-lg px-3 text-sm font-medium hover:bg-black/5 aria-[current=page]:bg-orange-100 aria-[current=page]:text-orange-900 dark:hover:bg-white/10 dark:aria-[current=page]:bg-orange-950 dark:aria-[current=page]:text-orange-200"
                        >
                            {t(link.label)}
                        </Link>
                    ))}
                </nav>
                <div className="min-w-0 space-y-4">{children}</div>
            </div>
        </AppLayout>
    );
}
