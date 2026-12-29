/** Screens that belong to a module whose address they do not start with. */
const parents: Record<string, string> = {
    '/create/post': '/feed',
    '/create/story': '/stories',
    '/create/photo': '/photos',
    '/create/group': '/groups',
    '/create/event': '/events',
    '/create/listing': '/marketplace',
};

export const pathOf = (url: string) => url.split(/[?#]/)[0];

/** The address of the module the screen at `url` is part of. */
export function parentOf(url: string): string {
    const path = pathOf(url);
    // The links to the settings lead to their first screen.
    if (path.startsWith('/settings/')) return '/settings/profile';

    return parents[path] ?? `/${path.split('/')[1] ?? ''}`;
}

/**
 * The `aria-current` of a link to `href` while the screen at `url` is open: `page` for that
 * very screen, `true` for the module it belongs to.
 */
export function currentOf(url: string, href: string): 'page' | 'true' | undefined {
    if (pathOf(url) === href) return 'page';

    return parentOf(url) === href ? 'true' : undefined;
}

/**
 * One's own card lives at its handle while the links to it use the permanent address: this
 * gives the permanent one for both, so the link is marked.
 */
export function ownAddress(url: string, user: { id: number; handle: string | null }): string {
    return user.handle && pathOf(url).toLowerCase() === `/u/${user.handle}` ? `/profiles/${user.id}` : url;
}

/** The public pages of fixed text: the only ones fetched before they are asked for. */
export const isStaticPage = (href: string) =>
    ['/about', '/help', '/terms', '/privacy', '/community-rules', '/cookies'].includes(href);
