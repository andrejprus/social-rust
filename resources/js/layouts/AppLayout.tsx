import { Head, Link, router, usePage } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { Icon, Logo, type IconName } from '../components/icons';
import { Avatar, mutedClass, Status } from '../components/ui';
import { useT, type Key } from '../lib/i18n';
import { useTheme } from '../lib/theme';

type NavItem = { href: string; icon: IconName; label: Key };

const tabs: NavItem[] = [
    { href: '/home', icon: 'home', label: 'nav.home' },
    { href: '/friends', icon: 'friends', label: 'nav.friends' },
    { href: '/videos', icon: 'videos', label: 'nav.videos' },
    { href: '/marketplace', icon: 'marketplace', label: 'nav.marketplace' },
    { href: '/groups', icon: 'groups', label: 'nav.groups' },
];

const shortcuts: NavItem[] = [
    { href: '/friends', icon: 'friends', label: 'nav.friends' },
    { href: '/messages', icon: 'messages', label: 'nav.messages' },
    { href: '/groups', icon: 'groups', label: 'nav.groups' },
    { href: '/marketplace', icon: 'marketplace', label: 'nav.marketplace' },
    { href: '/videos', icon: 'videos', label: 'nav.videos' },
    { href: '/saved', icon: 'saved', label: 'nav.saved' },
];

const roundButton =
    'flex h-10 w-10 items-center justify-center rounded-full bg-zinc-200 hover:bg-zinc-300 dark:bg-zinc-800 dark:hover:bg-zinc-700';
const row =
    'flex min-h-11 w-full items-center gap-3 rounded-lg px-2 text-left text-sm font-medium hover:bg-black/5 dark:hover:bg-white/10';

interface Props {
    title: string;
    children: ReactNode;
    /** Pages such as settings and the profile take the whole width. */
    sidebars?: boolean;
}

export default function AppLayout({ title, children, sidebars = true }: Props) {
    const t = useT();
    const theme = useTheme();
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
        <div className="min-h-screen bg-zinc-100 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
            <Head title={title} />

            <header className="sticky top-0 z-20 border-b border-black/10 bg-white dark:border-white/10 dark:bg-zinc-900">
                <div className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-2 px-3 md:h-14 md:grid-cols-[minmax(0,1fr)_minmax(0,36rem)_minmax(0,1fr)]">
                    <div className="flex h-14 min-w-0 items-center gap-2">
                        <Link href="/home" aria-label={t('nav.home')} className="rounded-xl">
                            <Logo />
                        </Link>
                        <div className="relative w-full max-w-60">
                            <Icon name="search" className="absolute top-2.5 left-3 h-5 w-5 text-zinc-500" />
                            <input
                                type="search"
                                disabled
                                aria-label={t('search.unavailable')}
                                title={t('search.unavailable')}
                                placeholder={t('search.placeholder')}
                                className="h-10 w-full cursor-not-allowed rounded-full bg-zinc-100 pr-3 pl-10 text-sm dark:bg-zinc-800"
                            />
                        </div>
                    </div>

                    <nav
                        aria-label={t('nav.main')}
                        className="order-last col-span-2 grid grid-cols-5 md:order-none md:col-span-1 md:h-full"
                    >
                        {tabs.map((tab) => (
                            <Link
                                key={tab.href}
                                href={tab.href}
                                aria-label={t(tab.label)}
                                aria-current={current(tab.href) ? 'page' : undefined}
                                title={t(tab.label)}
                                className="flex h-12 items-center justify-center border-b-3 border-transparent text-zinc-500 hover:bg-black/5 aria-[current=page]:border-orange-700 aria-[current=page]:text-orange-700 md:h-full dark:text-zinc-400 dark:hover:bg-white/10 dark:aria-[current=page]:text-orange-500"
                            >
                                <Icon name={tab.icon} className="h-6 w-6" />
                            </Link>
                        ))}
                    </nav>

                    <div className="flex items-center justify-end gap-2">
                        <Link
                            href="/messages"
                            aria-label={t('nav.messages')}
                            title={t('nav.messages')}
                            className={roundButton}
                        >
                            <Icon name="messages" />
                        </Link>
                        <Link
                            href="/notifications"
                            aria-label={t('nav.notifications')}
                            title={t('nav.notifications')}
                            className={roundButton}
                        >
                            <Icon name="notifications" />
                        </Link>
                        <details ref={menu} className="relative">
                            <summary
                                aria-label={t('nav.account_menu')}
                                className="flex cursor-pointer list-none rounded-full [&::-webkit-details-marker]:hidden"
                            >
                                <Avatar user={user} />
                            </summary>
                            <div className="absolute right-0 mt-2 max-h-[75vh] w-72 overflow-y-auto rounded-xl bg-white p-2 shadow-xl ring-1 ring-black/10 dark:bg-zinc-900 dark:ring-white/10">
                                <Link href="/profile" className={row}>
                                    <Avatar user={user} />
                                    <span className="truncate">{user.name}</span>
                                </Link>
                                <hr className="my-2 border-black/10 dark:border-white/10" />
                                <Link href="/saved" className={`${row} lg:hidden`}>
                                    <Icon name="saved" />
                                    {t('nav.saved')}
                                </Link>
                                <Link href="/settings/profile" className={row}>
                                    <Icon name="settings" />
                                    {t('nav.settings')}
                                </Link>
                                <button type="button" onClick={theme.toggle} aria-pressed={theme.dark} className={row}>
                                    <Icon name={theme.dark ? 'sun' : 'moon'} />
                                    {t('theme.toggle')}
                                </button>
                                <button type="button" onClick={() => router.post('/logout')} className={row}>
                                    <Icon name="logout" />
                                    {t('auth.logout')}
                                </button>
                            </div>
                        </details>
                    </div>
                </div>
            </header>

            <div className="mx-auto flex max-w-7xl justify-center gap-6 px-3 py-4">
                {sidebars && (
                    <aside className="sticky top-18 hidden w-64 shrink-0 self-start lg:block">
                        <Link href="/profile" className={row}>
                            <Avatar user={user} className="h-9 w-9 text-xs" />
                            <span className="truncate">{user.name}</span>
                        </Link>
                        {shortcuts.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                aria-current={current(item.href) ? 'page' : undefined}
                                className={`${row} aria-[current=page]:bg-black/5 dark:aria-[current=page]:bg-white/10`}
                            >
                                <Icon name={item.icon} className="h-6 w-6 text-orange-700 dark:text-orange-500" />
                                {t(item.label)}
                            </Link>
                        ))}
                    </aside>
                )}

                <main className={`w-full min-w-0 space-y-4 ${sidebars ? 'max-w-xl' : 'max-w-4xl'}`}>
                    <Status />
                    {children}
                </main>

                {sidebars && (
                    <aside className="sticky top-18 hidden w-64 shrink-0 self-start xl:block">
                        <h2 className="px-2 font-semibold text-zinc-600 dark:text-zinc-400">{t('contacts.title')}</h2>
                        <p className={`mt-1 px-2 ${mutedClass}`}>{t('contacts.empty')}</p>
                    </aside>
                )}
            </div>
        </div>
    );
}
