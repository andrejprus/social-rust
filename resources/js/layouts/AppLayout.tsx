import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { Icon, Logo, ThemeIcon, type IconName } from '../components/icons';
import { Avatar, Status } from '../components/ui';
import { useT, type Key } from '../lib/i18n';
import { toggleTheme } from '../lib/theme';

type NavItem = { href: string; icon: IconName; label: Key };

const tabs: NavItem[] = [
    { href: '/feed', icon: 'house', label: 'nav.home' },
    { href: '/people', icon: 'user-group', label: 'nav.people' },
    { href: '/videos', icon: 'tv', label: 'nav.videos' },
    { href: '/marketplace', icon: 'store', label: 'nav.marketplace' },
    { href: '/groups', icon: 'users', label: 'nav.groups' },
];

const shortcuts: NavItem[] = [
    { href: '/people', icon: 'user-group', label: 'nav.people' },
    { href: '/messages', icon: 'comment-dots', label: 'nav.messages' },
    { href: '/groups', icon: 'users', label: 'nav.groups' },
    { href: '/marketplace', icon: 'store', label: 'nav.marketplace' },
    { href: '/videos', icon: 'tv', label: 'nav.videos' },
    { href: '/saved', icon: 'bookmark', label: 'nav.saved' },
];

interface Props {
    title: string;
    children: ReactNode;
    /** Pages such as settings and the profile take the whole width. */
    sidebars?: boolean;
}

export default function AppLayout({ title, children, sidebars = true }: Props) {
    const t = useT();
    const { url, props } = usePage();
    const user = props.user!;
    const menu = useRef<HTMLDetailsElement>(null);
    const current = (href: string) => url.split('?')[0] === href;

    useEffect(() => {
        const close = (event: Event) => {
            const escaped = event instanceof KeyboardEvent && event.key === 'Escape';
            const outside = event.type === 'click' && !menu.current?.contains(event.target as Node);
            if ((escaped || outside) && menu.current) menu.current.open = false;
        };

        document.addEventListener('click', close);
        document.addEventListener('keydown', close);

        return () => {
            document.removeEventListener('click', close);
            document.removeEventListener('keydown', close);
        };
    }, []);

    return (
        <>
            <Head title={title} />

            <header className="topbar">
                <div className="topbar-grid">
                    <div className="flex h-14 min-w-0 items-center gap-2">
                        <Link href="/feed" aria-label={t('nav.home')} className="rounded-xl">
                            <Logo />
                        </Link>
                        <div className="search">
                            <Icon name="magnifying-glass" />
                            <input
                                type="search"
                                disabled
                                aria-label={t('search.unavailable')}
                                title={t('search.unavailable')}
                                placeholder={t('search.placeholder')}
                            />
                        </div>
                    </div>

                    <nav aria-label={t('nav.main')} className="tab-nav">
                        {tabs.map((tab) => (
                            <Link
                                key={tab.href}
                                href={tab.href}
                                aria-label={t(tab.label)}
                                aria-current={current(tab.href) ? 'page' : undefined}
                                title={t(tab.label)}
                                className="tab"
                            >
                                <Icon name={tab.icon} />
                            </Link>
                        ))}
                    </nav>

                    <div className="flex items-center justify-end gap-2">
                        <Link
                            href="/messages"
                            aria-label={t('nav.messages')}
                            title={t('nav.messages')}
                            className="btn-round"
                        >
                            <Icon name="comment-dots" />
                        </Link>
                        <Link
                            href="/notifications"
                            aria-label={t('nav.notifications')}
                            title={t('nav.notifications')}
                            className="btn-round"
                        >
                            <Icon name="bell" />
                        </Link>
                        <details ref={menu} className="relative">
                            <summary className="flex min-h-11 cursor-pointer list-none items-center rounded-full [&::-webkit-details-marker]:hidden">
                                <span className="sr-only">{t('nav.account_menu')}</span>
                                <Avatar user={user} />
                            </summary>
                            <div className="popover">
                                <Link href={user.handle ? `/profiles/${user.id}` : '/onboarding'} className="nav-row">
                                    <Avatar user={user} />
                                    <span className="truncate">{user.name}</span>
                                </Link>
                                <hr className="divider" />
                                <Link href="/saved" className="nav-row lg:hidden">
                                    <Icon name="bookmark" />
                                    {t('nav.saved')}
                                </Link>
                                <Link href="/settings/profile" className="nav-row">
                                    <Icon name="gear" />
                                    {t('nav.settings')}
                                </Link>
                                <button type="button" onClick={toggleTheme} className="nav-row">
                                    <ThemeIcon />
                                    {t('theme.toggle')}
                                </button>
                                <button type="button" onClick={() => router.post('/logout')} className="nav-row">
                                    <Icon name="right-from-bracket" />
                                    {t('auth.logout')}
                                </button>
                            </div>
                        </details>
                    </div>
                </div>
            </header>

            <div className="shell">
                {sidebars && (
                    <aside className="sidebar lg:block">
                        <Link href={user.handle ? `/profiles/${user.id}` : '/onboarding'} className="nav-row">
                            <Avatar user={user} className="avatar-small" />
                            <span className="truncate">{user.name}</span>
                        </Link>
                        {shortcuts.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                aria-current={current(item.href) ? 'page' : undefined}
                                className="nav-row"
                            >
                                <Icon name={item.icon} className="nav-icon" />
                                {t(item.label)}
                            </Link>
                        ))}
                    </aside>
                )}

                <main className={sidebars ? 'feed' : 'page-wide'}>
                    <Status />
                    {children}
                </main>

                {sidebars && (
                    <aside className="sidebar xl:block">
                        <h2 className="px-2 font-semibold text-zinc-600 dark:text-zinc-400">{t('contacts.title')}</h2>
                        <p className="muted mt-1 px-2">{t('contacts.empty')}</p>
                    </aside>
                )}
            </div>
        </>
    );
}
