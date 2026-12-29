import type { IconName } from '../components/AppIcon';
import { pathOf } from './nav';

/** The help topics of the screens that exist, in the order of the help page. */
export const helpTopics = {
    navigation: 'sections',
    feed: 'home',
    search: 'search',
    posts: 'posts',
    profile: 'user',
    friends: 'friends',
    names: 'at',
    privacy: 'lock',
    blocks: 'forbidden',
    security: 'key',
    two_factor: 'shield',
    delete_account: 'delete',
    sign_in: 'login',
} satisfies Record<string, IconName>;

export type HelpTopic = keyof typeof helpTopics;

const screens: [RegExp, HelpTopic][] = [
    [/^\/feed$/, 'feed'],
    [/^\/search$/, 'search'],
    [/^\/posts(\/|$)/, 'posts'],
    [/^\/friends(\/|$)|^\/settings\/friends$|^\/u\/[^/]+\/friends$/, 'friends'],
    [/^\/settings\/profile$|^\/(u|profiles)\//, 'profile'],
    [/^\/settings\/name$/, 'names'],
    [/^\/settings\/privacy$/, 'privacy'],
    [/^\/settings\/blocks(\/|$)/, 'blocks'],
    [/^\/settings\/security$/, 'security'],
    [/^\/settings\/two-factor$/, 'two_factor'],
    [/^\/settings\/delete-account$/, 'delete_account'],
    [/^\/(login|register|forgot-password|reset-password|email|two-factor-challenge|account-recovery)(\/|$)/, 'sign_in'],
];

/** The topic about the screen at `url`; finding one's way for every screen without its own. */
export function helpTopicOf(url: string): HelpTopic {
    const path = pathOf(url);

    return screens.find(([pattern]) => pattern.test(path))?.[1] ?? 'navigation';
}
