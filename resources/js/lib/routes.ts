import type { IconName } from '../components/AppIcon';

/**
 * The icon of every screen of the application, by its route. `tools/icons.mjs` stops the build
 * when a route of `src/routes/web.rs` is missing here.
 */
export const routeIcons: Record<string, IconName> = {
    '/': 'home',
    '/login': 'login',
    '/register': 'user-plus',
    '/register/check-email': 'mail-check',
    '/forgot-password': 'key',
    '/reset-password/{token}': 'key',
    '/account-recovery': 'mail-forward',
    '/two-factor-challenge': 'shield',
    '/confirm-password': 'lock',
    '/email/verify': 'mail-check',
    '/email/verify/{id}/{hash}': 'mail-check',
    '/terms': 'terms',
    '/privacy': 'privacy',
    '/u/{handle}': 'user',
    '/profiles/{id}': 'user',
    '/onboarding': 'list-check',
    '/feed': 'home',
    '/people': 'friends',
    '/friends': 'friends',
    '/friends/{id}': 'user',
    '/friends/requests': 'user-plus',
    '/u/{handle}/friends': 'friends',
    '/settings/friends': 'friends',
    '/messages': 'messages',
    '/groups': 'groups',
    '/videos': 'videos',
    '/marketplace': 'market',
    '/notifications': 'notifications',
    '/saved': 'saved',
    '/settings/profile': 'user',
    '/settings/name': 'at',
    '/settings/privacy': 'lock',
    '/settings/blocks': 'forbidden',
    '/settings/blocks/new': 'forbidden',
    '/settings/blocks/new/{user}': 'forbidden',
    '/settings/security': 'key',
    '/settings/two-factor': 'shield',
    '/settings/delete-account': 'delete',
    '/search': 'search',
    '/sections': 'sections',
    '/about': 'about',
    '/help': 'help',
    '/contact': 'contact',
    '/report': 'report',
    '/community-rules': 'rules',
    '/cookies': 'cookies',
    '/events': 'events',
    '/pages': 'pages',
    '/forum': 'forum',
    '/wiki': 'wiki',
    '/places': 'places',
    '/trips': 'trips',
    '/learning': 'learning',
    '/jobs': 'jobs',
    '/services': 'services',
    '/shops': 'shops',
    '/photos': 'album',
    '/stories': 'story',
    '/articles': 'articles',
    '/polls': 'polls',
    '/plans': 'plans',
    '/games': 'games',
    '/memories': 'memories',
    '/wishlists': 'wishlists',
    '/goals': 'goals',
    '/reminders': 'reminders',
    '/journal': 'journal',
    '/dating': 'dating',
    '/create/post': 'posts',
    '/create/story': 'story',
    '/create/photo': 'photo',
    '/create/group': 'groups',
    '/create/event': 'events',
    '/create/listing': 'listing',
    '/design/icons': 'catalog',
};

/** Routes that answer with a file or with data, so no screen shows them. */
export const dataRoutes = [
    '/home',
    '/settings',
    '/profile',
    '/avatars/users/{file}',
    '/settings/handle/availability',
    '/settings/privacy/check',
    '/settings/privacy/reach',
    '/settings/blocks/count',
    '/friends/requests/count',
    '/friends/count',
];

const patterns = Object.entries(routeIcons).map(
    ([route, icon]) => [new RegExp(`^${route.replace(/\{[^}]+\}/g, '[^/]+')}$`), icon] as const,
);

export function iconOfPath(url: string): IconName {
    const path = url.split(/[?#]/)[0];

    return routeIcons[path] ?? patterns.find(([pattern]) => pattern.test(path))?.[1] ?? 'unknown';
}
