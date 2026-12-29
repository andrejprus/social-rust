import '@inertiajs/core';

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

export type Audience = 'everyone' | 'members' | 'only_me';

export type ProfilePart = 'card' | 'bio' | 'birth_date' | 'gender';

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
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            locale: string;
            direction: 'ltr' | 'rtl';
            translations: Record<string, unknown>;
            user: User | null;
            status: string | null;
        };
    }
}
