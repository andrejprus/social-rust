import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import AppLayout from '../layouts/AppLayout';
import { useT, type Key } from '../lib/i18n';

/** Every module of the portal the account may open. */
export default function Sections() {
    const t = useT();
    const { modules } = usePage().props.navigation;

    return (
        <AppLayout title={t('nav.sections')} sidebars={false}>
            <h1 className="title-page">{t('nav.sections')}</h1>
            <p className="muted">{t('sections.text')}</p>
            <ul className="sections-grid">
                {modules.map((module) => (
                    <li key={module.key} className="card">
                        <Link href={module.path} className="nav-row">
                            <AppIcon name={module.icon} />
                            {t(`nav.${module.key}` as Key)}
                        </Link>
                    </li>
                ))}
            </ul>
        </AppLayout>
    );
}
