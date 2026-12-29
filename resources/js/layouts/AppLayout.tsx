import { Head, Link, router, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { Logo, ThemeIcon } from '../components/icons';
import { Menu } from '../components/Menu';
import { Toaster } from '../components/Toaster';
import { Tooltip } from '../components/Tooltip';
import { Avatar, Status } from '../components/ui';
import { useT, type Key } from '../lib/i18n';
import { toggleTheme } from '../lib/theme';

type NavItem = { href: string; icon: IconName; label: Key };

const tabs: NavItem[] = [
    { href: '/feed', icon: 'home', label: 'nav.home' },
    { href: '/people', icon: 'friends', label: 'nav.people' },
    { href: '/videos', icon: 'videos', label: 'nav.videos' },
    { href: '/marketplace', icon: 'market', label: 'nav.marketplace' },
    { href: '/groups', icon: 'groups', label: 'nav.groups' },
];

const shortcuts: NavItem[] = [
    { href: '/people', icon: 'friends', label: 'nav.people' },
    { href: '/messages', icon: 'messages', label: 'nav.messages' },
    { href: '/groups', icon: 'groups', label: 'nav.groups' },
    { href: '/marketplace', icon: 'market', label: 'nav.marketplace' },
    { href: '/videos', icon: 'videos', label: 'nav.videos' },
    { href: '/saved', icon: 'saved', label: 'nav.saved' },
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
    const current = (href: string) => url.split('?')[0] === href;

    return (
        <>
            <Head title={title} />

            <header className="topbar">
                <div className="topbar-grid">
                    <div className="flex h-14 min-w-0 items-center gap-2">
                        <Link href="/feed" aria-label={t('nav.home')} className="rounded-xl">
                            <Logo />
                        </Link>
                        <Tooltip text={t('search.unavailable')} align="start" className="search">
                            <span className="search-box">
                                <AppIcon name="search" />
                                <input
                                    type="search"
                                    readOnly
                                    aria-disabled="true"
                                    aria-label={t('search.unavailable')}
                                    placeholder={t('search.placeholder')}
                                />
                            </span>
                        </Tooltip>
                    </div>

                    <nav aria-label={t('nav.main')} className="tab-nav">
                        {tabs.map((tab) => (
                            <Link
                                key={tab.href}
                                href={tab.href}
                                aria-current={current(tab.href) ? 'page' : undefined}
                                className="tab"
                            >
                                <AppIcon name={tab.icon} />
                                <span className="tab-label">{t(tab.label)}</span>
                            </Link>
                        ))}
                    </nav>

                    <div className="flex items-center justify-end gap-2">
                        <Tooltip text={t('nav.messages')} align="end">
                            <Link href="/messages" aria-label={t('nav.messages')} className="btn-round">
                                <AppIcon name="messages" />
                            </Link>
                        </Tooltip>
                        <Tooltip text={t('nav.notifications')} align="end">
                            <Link href="/notifications" aria-label={t('nav.notifications')} className="btn-round">
                                <AppIcon name="notifications" />
                            </Link>
                        </Tooltip>
                        <Menu
                            label={t('nav.account_menu')}
                            triggerClass="menu-avatar"
                            trigger={<Avatar user={user} />}
                            items={[
                                {
                                    label: user.name,
                                    href: user.handle ? `/u/${user.handle}` : '/onboarding',
                                    icon: <Avatar user={user} />,
                                },
                                { label: t('nav.saved'), href: '/saved', icon: 'saved', className: 'lg:hidden' },
                                { label: t('nav.settings'), href: '/settings/profile', icon: 'settings' },
                                { label: t('theme.toggle'), onSelect: toggleTheme, icon: <ThemeIcon /> },
                                { label: t('auth.logout'), onSelect: () => router.post('/logout'), icon: 'logout' },
                            ]}
                        />
                    </div>
                </div>
            </header>

            <div className="shell">
                {sidebars && (
                    <aside className="sidebar lg:block">
                        <Link href={user.handle ? `/u/${user.handle}` : '/onboarding'} className="nav-row">
                            <Avatar user={user} className="avatar-small" />
                            <span className="truncate">{user.name}</span>
                        </Link>
                        <Link href="/home" aria-current={current('/home') ? 'page' : undefined} className="nav-row">
                            <AppIcon name="home" className="nav-icon" />
                            {t('nav.home')}
                        </Link>
                        {shortcuts.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                aria-current={current(item.href) ? 'page' : undefined}
                                className="nav-row"
                            >
                                <AppIcon name={item.icon} className="nav-icon" />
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
                        <h2 className="rail-title">
                            <AppIcon name="friends" />
                            {t('contacts.title')}
                        </h2>
                        <p className="muted mt-1 px-2">{t('contacts.empty')}</p>
                    </aside>
                )}
            </div>
            <Toaster />
        </>
    );
}
