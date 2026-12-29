import '@inertiajs/core';

export interface User {
    id: number;
    firstName: string;
    lastName: string;
    name: string;
    email: string;
    birthDate: string | null;
    gender: 'female' | 'male' | 'custom' | null;
    avatarUrl: string | null;
    verified: boolean;
    twoFactor: boolean;
    joinedAt: string;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            locale: string;
            translations: Record<string, unknown>;
            user: User | null;
            status: string | null;
        };
    }
}
