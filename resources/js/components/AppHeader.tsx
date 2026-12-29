import { Link, router, usePage } from '@inertiajs/react';

import { helpTopicOf, helpTopics } from '../lib/help';
import { useT, type Key } from '../lib/i18n';
import { currentOf, ownAddress } from '../lib/nav';
import { forgetOrigin } from '../lib/origin';
import { toggleTheme } from '../lib/theme';
import type { NavItem } from '../types';
import { AppIcon, type IconName } from './AppIcon';
import { Disclosure } from './Disclosure';
import { Logo } from './icons';
import { Menu, type MenuItem } from './Menu';
import { NetworkIndicator, OfflineBar } from './NetworkStatus';
import { SearchForm } from './SearchForm';
import { Tooltip } from './Tooltip';
import { Avatar } from './ui';

/** An empty panel of the header with the way to its full screen. */
function Panel({
    icon,
    title,
    text,
    href,
    open,
}: {
    icon: IconName;
    title: string;
    text: string;
    href: string;
    open: string;
}) {
    return (
        <div className="panel">
            <h2 className="title-card label-icon">
                <AppIcon name={icon} />
                {title}
            </h2>
            <p className="muted">{text}</p>
            <Link href={href} className="link">
                <AppIcon name="forward" />
                {open}
            </Link>
        </div>
    );
}

export function ContextHelp() {
    const t = useT();
    const { url } = usePage();
    const topic = helpTopicOf(url);

    return (
        <Panel
            icon={helpTopics[topic]}
            title={t(`help.${topic}_title`)}
            text={t(`help.${topic}_text`)}
            href={`/help#${topic}`}
            open={t('help.open')}
        />
    );
}

/**
 * The header of the signed-in application. It offers what the server listed for this account,
 * so an unfinished account sees no way into the members' part.
 */
export function AppHeader({ endless = false }: { endless?: boolean }) {
    const t = useT();
    const { url, props } = usePage();
    const { navigation, name } = props;
    const user = props.user!;
    const member = navigation.tabs.length > 0;
    const label = (item: NavItem) => t(`nav.${item.key}` as Key);
    const entry = (item: NavItem): MenuItem => ({
        label: label(item),
        href: item.path,
        icon: item.icon,
        current: currentOf(ownAddress(url, user), item.path),
    });
    const has = (key: string) => navigation.modules.some((module) => module.key === key);
    const tasks = navigation.tasks;
    // The menu's way to help opens at the topic of the screen one is on.
    const helpHere = `/help#${helpTopicOf(url)}`;

    const account: MenuItem[] = [
        ...navigation.account.map((item) =>
            item.key === 'profile' ? { ...entry(item), label: user.name } : entry(item),
        ),
        ...(navigation.context
            ? [{ ...entry(navigation.context), label: t('context.acting_as'), className: 'lg:hidden' }]
            : []),
        ...tasks.map((task) => ({
            label: t(`task.${task.key}` as Key),
            href: task.path,
            icon: task.icon,
            className: 'lg:hidden',
        })),
        ...(member
            ? [{ label: t('nav.sections'), href: '/sections', icon: 'sections' as const, className: 'lg:hidden' }]
            : []),
        // An endless list never reaches its footer, so the footer's links are here as well.
        ...(endless
            ? [...navigation.footer.help, ...navigation.footer.rules].map((item) => ({
                  ...entry(item),
                  ...(item.key === 'help' ? { href: helpHere } : { className: 'xl:hidden' }),
              }))
            : [{ label: t('nav.help'), href: helpHere, icon: 'help' as const, className: 'lg:hidden' }]),
        { label: t('theme.toggle'), onSelect: toggleTheme, icon: 'theme' },
        {
            label: t('auth.logout'),
            onSelect: () => {
                forgetOrigin();
                router.post('/logout');
            },
            icon: 'logout',
        },
    ];

    return (
        <header className="topbar">
            <div className="topbar-grid">
                <div className="flex h-14 min-w-0 items-center gap-1 sm:gap-2">
                    <Tooltip text={t('nav.home')} align="start">
                        <Link href={member ? '/feed' : '/'} aria-label={t('nav.home')} className="rounded-xl">
                            <Logo />
                        </Link>
                    </Tooltip>
                    {member && (
                        <Disclosure
                            label={t('search.open', { name })}
                            icon="search"
                            align="start"
                            triggerClass="search-trigger"
                            panelClass="popover-form"
                            trigger={
                                <span aria-hidden="true" className="truncate max-xl:hidden">
                                    {t('search.placeholder')}
                                </span>
                            }
                        >
                            <div className="panel">
                                <SearchForm />
                            </div>
                        </Disclosure>
                    )}
                </div>

                {member ? (
                    <nav aria-label={t('nav.main')} className="tab-nav">
                        {navigation.tabs.map((tab) => (
                            <Link key={tab.key} href={tab.path} aria-current={currentOf(url, tab.path)} className="tab">
                                <AppIcon name={tab.icon} />
                                <span className="tab-label">{label(tab)}</span>
                            </Link>
                        ))}
                    </nav>
                ) : (
                    <span />
                )}

                <div className="flex items-center justify-end gap-1">
                    {navigation.create.length > 0 && (
                        <Menu
                            label={t('nav.create')}
                            icon="create"
                            triggerClass="btn-round"
                            items={navigation.create.map(entry)}
                        />
                    )}
                    {member && (
                        <Menu
                            label={t('nav.sections')}
                            icon="sections"
                            triggerClass="btn-round"
                            className="max-lg:hidden"
                            panelClass="popover-grid"
                            items={[
                                ...navigation.modules.map(entry),
                                { label: t('nav.customize'), href: '/sections', icon: 'settings' },
                            ]}
                        />
                    )}
                    {has('messages') && (
                        <Disclosure label={t('nav.messages')} icon="messages">
                            <Panel
                                icon="messages"
                                title={t('nav.messages')}
                                text={t('panel.messages_empty')}
                                href="/messages"
                                open={t('panel.messages_open')}
                            />
                        </Disclosure>
                    )}
                    {member && (
                        <Disclosure label={t('nav.notifications')} icon="notifications">
                            <Panel
                                icon="notifications"
                                title={t('nav.notifications')}
                                text={t('panel.notifications_empty')}
                                href="/notifications"
                                open={t('panel.notifications_open')}
                            />
                        </Disclosure>
                    )}
                    {tasks.length > 0 && (
                        <Disclosure
                            label={t('task.title_count', { count: tasks.length })}
                            icon="tasks"
                            triggerClass="btn-round counted"
                            className="max-lg:hidden"
                            trigger={
                                <span aria-hidden="true" className="count">
                                    {tasks.length}
                                </span>
                            }
                        >
                            <div className="panel">
                                <h2 className="title-card">{t('task.title')}</h2>
                                <ul>
                                    {tasks.map((task) => (
                                        <li key={task.key}>
                                            <Link href={task.path} className="nav-row">
                                                <AppIcon name={task.icon} />
                                                {t(`task.${task.key}` as Key)}
                                            </Link>
                                        </li>
                                    ))}
                                </ul>
                            </div>
                        </Disclosure>
                    )}
                    <Disclosure label={t('help.context')} icon="help" className="max-lg:hidden">
                        <ContextHelp />
                    </Disclosure>
                    <NetworkIndicator />
                    <Menu
                        label={
                            tasks.length > 0
                                ? t('nav.account_menu_count', { count: tasks.length })
                                : t('nav.account_menu')
                        }
                        triggerClass="menu-avatar"
                        icon="expand"
                        trigger={
                            <>
                                <Avatar user={user} />
                                {tasks.length > 0 && <span className="count menu-count lg:hidden">{tasks.length}</span>}
                            </>
                        }
                        items={account}
                    />
                </div>
            </div>
            <OfflineBar />
        </header>
    );
}
