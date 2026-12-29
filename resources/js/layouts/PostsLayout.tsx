import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { buttonClass } from '../components/ui';
import { useT, type Key } from '../lib/i18n';

const screens: { href: string; label: Key; icon: IconName }[] = [
    { href: '/posts', label: 'posts.all', icon: 'posts' },
    { href: '/posts/drafts', label: 'posts.drafts', icon: 'edit' },
    { href: '/posts/scheduled', label: 'posts.scheduled', icon: 'calendar' },
    { href: '/posts/mentions', label: 'posts.mentions', icon: 'at' },
    { href: '/posts/coauthoring', label: 'posts.coauthoring', icon: 'friends' },
    { href: '/posts?stage=archived', label: 'posts.archive', icon: 'saved' },
    { href: '/posts?stage=trashed', label: 'posts.deleted', icon: 'delete' },
];

/** Which of the screens the address is: its path, and the stage it asks for. */
function screenOf(url: string) {
    const address = new URL(url, 'http://local');
    const stage = address.searchParams.get('stage');
    if (address.pathname !== '/posts') return address.pathname;

    return stage === 'archived' || stage === 'trashed' ? `/posts?stage=${stage}` : '/posts';
}

/** One's own posts: everything, the drafts, the archive and what was deleted. */
export default function PostsLayout({
    title,
    createFrom,
    children,
}: {
    title: string;
    /** Offers a new post, returning to this address afterwards. */
    createFrom?: string;
    children: ReactNode;
}) {
    const t = useT();
    const { url } = usePage();
    const current = screenOf(url);

    return (
        <>
            <div className="flex flex-wrap items-center justify-between gap-2">
                <h1 className="title-page">{title}</h1>
                {createFrom && (
                    <Link href={`/posts/create?from=${createFrom}`} className={buttonClass()}>
                        <AppIcon name="create" />
                        {t('nav.create_post')}
                    </Link>
                )}
            </div>
            <nav aria-label={t('posts.yours')} className="chips">
                {screens.map((screen) => (
                    <Link
                        key={screen.href}
                        href={screen.href}
                        aria-current={current === screen.href ? 'page' : undefined}
                        className="settings-link"
                    >
                        <AppIcon name={screen.icon} />
                        {t(screen.label)}
                    </Link>
                ))}
            </nav>
            <div className="space-y-4" data-fade-panel>
                {children}
            </div>
        </>
    );
}
