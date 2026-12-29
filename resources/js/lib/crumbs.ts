import type { Navigation } from '../types';
import type { Key } from './i18n';
import { parentOf, pathOf } from './nav';

export interface Crumb {
    href: string;
    label: Key;
}

/** The screens above the one at `url`, from home down; the screen itself is not among them. */
export function crumbsOf(url: string, navigation: Navigation): Crumb[] {
    const path = pathOf(url);
    const member = navigation.tabs.length > 0;
    const home: Crumb = { href: member ? '/feed' : '/', label: 'nav.home' };
    if (path === '/feed' || path === '/') return [];
    if (path.startsWith('/settings/')) {
        // The first screen of the settings this account may open.
        const first = navigation.settings[0];

        return first && first.path !== path ? [home, { href: first.path, label: 'nav.settings' }] : [home];
    }

    // A post and its screens hang under the feed, one's own list under home.
    if (path.startsWith('/posts/')) {
        const own = path === '/posts/create' || /\/(drafts|edit|audience|versions|compare)$/.test(path);

        return member && own ? [home, { href: '/posts', label: 'posts.yours' }] : [home];
    }

    // One set, and the comparison of two, hang under the list of sets.
    if (path.startsWith('/feed/sets/')) return [home, { href: '/feed/sets', label: 'feedsets.title' }];

    // Screens below the friend list hang under it.
    if (path.startsWith('/friends/')) return [home, { href: '/friends', label: 'nav.friends' }];
    if (/^\/(circles|following|starter-sets)(\/|$)/.test(path)) {
        const trail: Crumb[] = [home, { href: '/friends', label: 'nav.friends' }];
        if (path.startsWith('/circles/')) trail.push({ href: '/circles', label: 'nav.circles' });
        if (path.startsWith('/starter-sets/')) trail.push({ href: '/starter-sets', label: 'nav.starter_sets' });

        return trail;
    }

    const known = (address: string) => navigation.modules.find((module) => module.path === address);
    // A screen that starts something hangs under its module, and every module outside the
    // tabs hangs under the list of all sections.
    const above = path.startsWith('/create/') ? known(parentOf(url)) : undefined;
    const module = above ?? known(path);
    const trail: Crumb[] = [home];
    if (module && !navigation.tabs.some((tab) => tab.path === module.path)) {
        trail.push({ href: '/sections', label: 'nav.sections' });
    }
    if (above && above.path !== home.href) trail.push({ href: above.path, label: `nav.${above.key}` as Key });

    return trail;
}
