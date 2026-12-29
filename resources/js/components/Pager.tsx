import { Link } from '@inertiajs/react';
import type { VisitOptions } from '@inertiajs/core';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { buttonClass } from './ui';

/** Keeps the address of a page link on this site, whatever host the server believes it has. */
const local = (url: string) => url.replace(/^[a-z]+:\/\/[^/]+/i, '');

/** The way to the neighbouring pages of a list; nothing while everything fits on one. */
export function Pager({
    label,
    previous,
    next,
    visit,
}: {
    label: string;
    previous: string | null;
    next: string | null;
    visit?: VisitOptions;
}) {
    const t = useT();

    if (!previous && !next) return null;

    return (
        <nav aria-label={label} className="flex justify-between gap-2">
            {[
                { url: previous, label: 'pagination.previous', icon: 'back' } as const,
                { url: next, label: 'pagination.next', icon: 'forward' } as const,
            ].map(({ url, label, icon }) =>
                url ? (
                    <Link
                        key={label}
                        href={local(url)}
                        preserveScroll
                        preserveState
                        className={buttonClass('secondary')}
                        {...visit}
                    >
                        <AppIcon name={icon} />
                        {t(label)}
                    </Link>
                ) : (
                    <span key={label} />
                ),
            )}
        </nav>
    );
}
