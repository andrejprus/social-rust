import { Link, usePage } from '@inertiajs/react';

import { sidebarWidths, useArrangement } from '../lib/arrangement';
import { useT, type Key } from '../lib/i18n';
import { currentOf, ownAddress } from '../lib/nav';
import type { NavItem } from '../types';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { Tooltip } from './Tooltip';
import { Avatar } from './ui';

/**
 * The left list: oneself, the pinned sections and the service items. It folds to icons and
 * has three widths, both kept with the account.
 */
export function Sidebar() {
    const t = useT();
    const { url, props } = usePage();
    const user = props.user!;
    const { tabs, service, pinned, context, modules } = props.navigation;
    const arrangement = useArrangement();
    const { collapsed, width } = arrangement.sidebar;
    const step = sidebarWidths.indexOf(width);

    // Folded, only the icon shows: the words stay as the name and become the hint.
    const row = (item: NavItem, words: string, current = currentOf(url, item.path)) => {
        const link = (
            <Link href={item.path} aria-current={current} className="nav-row">
                <AppIcon name={item.icon} />
                <span className={collapsed ? 'sr-only' : 'truncate'}>{words}</span>
            </Link>
        );

        return collapsed ? (
            <Tooltip key={item.key} text={words} align="start">
                {link}
            </Tooltip>
        ) : (
            <span key={item.key} className="contents">
                {link}
            </span>
        );
    };
    const named = (item: NavItem) => row(item, t(`nav.${item.key}` as Key));
    // A module with no tab or row of its own is reached through "All sections", which is marked then.
    const listed = [...tabs, ...service, ...pinned].some((item) => currentOf(url, item.path));
    const elsewhere = !listed && modules.some((item) => currentOf(url, item.path));
    const all: NavItem = { key: 'sections', path: '/sections', icon: 'sections' };
    const profile = (
        <Link
            href={user.handle ? `/profiles/${user.id}` : '/onboarding'}
            aria-current={currentOf(ownAddress(url, user), `/profiles/${user.id}`)}
            className="nav-row"
        >
            <Avatar user={user} className="avatar-small" />
            <span className={collapsed ? 'sr-only' : 'truncate'}>{user.name}</span>
        </Link>
    );

    return (
        <aside className="sidebar sidebar-main lg:block" data-width={width} data-collapsed={collapsed || undefined}>
            {collapsed ? (
                <Tooltip text={user.name} align="start">
                    {profile}
                </Tooltip>
            ) : (
                profile
            )}
            {context && row(context, t('context.acting_as'))}
            {pinned.length > 0 && (
                <nav aria-label={t('sidebar.pinned')}>
                    {!collapsed && <h2 className="rail-title">{t('sidebar.pinned')}</h2>}
                    {pinned.map(named)}
                </nav>
            )}
            <nav aria-label={t('sidebar.service')} className="sidebar-service">
                {props.navigation.welcome !== null && props.navigation.welcome !== undefined && (
                    <Link href="/welcome" aria-current={currentOf(url, '/welcome')} className="nav-row">
                        <AppIcon name="home" />
                        <span className={collapsed ? 'sr-only' : undefined}>{t('nav.welcome')}</span>
                        {props.navigation.welcome && !collapsed && (
                            <span className="badge-new">{t('welcome.new')}</span>
                        )}
                    </Link>
                )}
                {service.filter((item) => !pinned.some((other) => other.key === item.key)).map(named)}
                {modules.length > 0 &&
                    row(all, t('nav.sections'), currentOf(url, all.path) ?? (elsewhere ? 'true' : undefined))}
            </nav>
            <div className="sidebar-tools">
                <IconButton
                    side="top"
                    icon={collapsed ? 'expand-menu' : 'collapse-menu'}
                    label={t(collapsed ? 'sidebar.expand' : 'sidebar.collapse')}
                    align="start"
                    aria-expanded={!collapsed}
                    busy={arrangement.running === 'collapse'}
                    onClick={() => arrangement.collapse(!collapsed)}
                />
                {!collapsed && (
                    <>
                        <IconButton
                            side="top"
                            icon="narrower"
                            label={t('sidebar.narrower')}
                            disabled={step === 0}
                            busy={arrangement.running === 'resize:-1'}
                            onClick={() => arrangement.resize(-1)}
                        />
                        <IconButton
                            side="top"
                            icon="wider"
                            label={t('sidebar.wider')}
                            disabled={step === sidebarWidths.length - 1}
                            busy={arrangement.running === 'resize:1'}
                            onClick={() => arrangement.resize(1)}
                        />
                    </>
                )}
            </div>
        </aside>
    );
}
