import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon } from '../components/AppIcon';
import { useT, type Key } from '../lib/i18n';
import AppLayout from './AppLayout';

export default function SettingsLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { url, props } = usePage();

    return (
        <AppLayout title={title} sidebars={false}>
            <h1 className="title-page">{t('settings.title')}</h1>
            <div className="settings-grid">
                <nav aria-label={t('settings.title')} className="settings-nav">
                    {props.navigation.settings.map((link) => (
                        <Link
                            key={link.key}
                            href={link.path}
                            aria-current={url.split('?')[0] === link.path ? 'page' : undefined}
                            className="settings-link"
                        >
                            <AppIcon name={link.icon} />
                            {t(`settings.${link.key}` as Key)}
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
