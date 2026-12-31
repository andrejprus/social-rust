import '@inertiajs/core';

import type { IconName } from './components/AppIcon';

export interface User {
    id: number;
    firstName: string;
    lastName: string;
    name: string;
    email: string;
    handle: string | null;
    birthDate: string | null;
    gender: 'female' | 'male' | 'custom' | null;
    avatarUrl: string | null;
    verified: boolean;
    twoFactor: boolean;
    joinedAt: string;
}

export type Audience = 'everyone' | 'members' | 'friends' | 'only_me';

export type BlockMode = 'block' | 'quiet';

export type ProfilePart =
    | 'card'
    | 'bio'
    | 'birth_date'
    | 'gender'
    | 'city'
    | 'education'
    | 'work'
    | 'profession'
    | 'languages'
    | 'interests';

/** Somebody as a list shows them. */
export interface PersonSummary {
    id: number;
    name: string;
    handle: string;
    avatarUrl: string | null;
}

export type CircleColor = 'blue' | 'green' | 'teal' | 'violet' | 'red' | 'amber';

export type CircleSymbol = 'friends' | 'star' | 'heart' | 'home' | 'briefcase' | 'school';

/** One of the reader's own circles. */
export interface CircleSummary {
    id: number;
    name: string;
    color: CircleColor;
    symbol: CircleSymbol;
    restricted: boolean;
    includeNewFriends: boolean;
    pinned: boolean;
    count: number;
}

export type WhoCanRequest = 'members' | 'friends_of_friends' | 'nobody';

/** How the signed-in member stands to the owner of a profile. */
export interface Relationship {
    /** Following would begin without the author being asked. */
    followAtOnce: boolean;
    state: 'none' | 'incoming' | 'outgoing' | 'friends' | 'unavailable';
    requestId: number | null;
    conditions: WhoCanRequest;
    mutual: number;
    follow: FollowState;
}

export type FollowState = 'none' | 'pending' | 'active' | 'unavailable';

export type FollowPolicy = 'open' | 'approval' | 'nobody';

/** How many people other than the owner see something. */
export interface Reach {
    members: number;
    signedOut: boolean;
}

export interface PublicCard {
    id: number;
    name: string;
    latinName: string | null;
    pronunciation: string | null;
    handle: string;
    avatarUrl: string | null;
    bio: string | null;
    birthDate: string | null;
    gender: 'female' | 'male' | 'custom' | null;
    /** The further kinds of detail the reader may see. */
    details?: { part: ProfilePart; values: string[] }[];
}

/** One thing that can be opened; its words are `nav.<key>`. */
export interface NavItem {
    key: string;
    path: string;
    icon: IconName;
}

export type SidebarWidth = 'narrow' | 'standard' | 'wide';

/** What the server says this visitor may open. */
export interface Navigation {
    tabs: NavItem[];
    service: NavItem[];
    modules: NavItem[];
    /** Sections kept at hand, in the owner's order. */
    pinned: NavItem[];
    sidebar: { collapsed: boolean; width: SidebarWidth };
    create: NavItem[];
    account: NavItem[];
    /** The settings screens; their words are `settings.<key>`. */
    settings: NavItem[];
    /** Who the member acts as; organisations are not built, so it is oneself. */
    context: NavItem | null;
    tasks: NavItem[];
    /** The introduction while it is on; true until it was opened. */
    welcome: boolean | null;
    footer: { sections: NavItem[]; account: NavItem[]; help: NavItem[]; rules: NavItem[] };
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            locale: import('./lib/i18n').Locale;
            direction: 'ltr' | 'rtl';
            /** The languages on offer, each code with its own name. */
            locales: Record<string, string>;
            translations: Record<string, unknown>;
            user: User | null;
            navigation: Navigation;
            year: number;
            /** Seconds a shown password stays readable. */
            passwordReveal: number;
            status: string | null;
            /** Seconds left of the session: unused (none while the browser stays signed in) and at most. */
            session?: import('./lib/session').Deadlines;
            /** True on the page that follows a session somebody else ended. */
            signedOut?: boolean | null;
            /** The unread events behind the bell; only members have one. */
            notifications: { unread: number } | null;
        };
    }
}
