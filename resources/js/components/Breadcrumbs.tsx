import { Link, usePage } from '@inertiajs/react';

import { crumbsOf } from '../lib/crumbs';
import { useT, type Key } from '../lib/i18n';
import { useOrigin } from '../lib/origin';
import { AppIcon } from './AppIcon';

/** Where the screen sits, and the way back to the section one came from. */
export function Breadcrumbs({ title }: { title: string }) {
    const t = useT();
    const { url, props } = usePage();
    const trail = crumbsOf(url, props.navigation);
    const origin = useOrigin();
    const back = origin && !trail.some((crumb) => crumb.href === origin.path) ? origin : null;

    if (trail.length === 0) return null;

    return (
        <div className="crumbs">
            <nav aria-label={t('crumbs.label')}>
                <ol>
                    {trail.map((crumb) => (
                        <li key={crumb.href}>
                            <Link href={crumb.href} className="crumb">
                                {t(crumb.label)}
                            </Link>
                            <AppIcon name="forward" size="sm" />
                        </li>
                    ))}
                    <li aria-current="page" className="truncate">
                        {title}
                    </li>
                </ol>
            </nav>
            {back && (
                <Link href={back.path} className="crumb">
                    <AppIcon name="back" size="sm" />
                    {t('crumbs.back_to', { name: t(`nav.${back.key}` as Key) })}
                </Link>
            )}
        </div>
    );
}
