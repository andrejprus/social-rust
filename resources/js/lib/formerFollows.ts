/**
 * The people one stopped following, kept in this browser only and only when asked. It is
 * private data of an account, so it goes as soon as nobody is signed in.
 */
export interface FormerFollow {
    id: number;
    name: string;
    handle: string;
}

const prefix = 'former-follows:';

export function formerFollows(user: number): FormerFollow[] {
    try {
        const stored: unknown = JSON.parse(localStorage.getItem(prefix + user) ?? '[]');

        return Array.isArray(stored) ? (stored as FormerFollow[]) : [];
    } catch {
        return [];
    }
}

export function keepFormerFollows(user: number, people: FormerFollow[]): void {
    try {
        if (people.length === 0) localStorage.removeItem(prefix + user);
        else localStorage.setItem(prefix + user, JSON.stringify(people.slice(0, 500)));
    } catch {
        // Storage that is full or switched off keeps nothing; unfollowing goes on.
    }
}

export function forgetFormerFollows(): void {
    try {
        Object.keys(localStorage)
            .filter((key) => key.startsWith(prefix))
            .forEach((key) => localStorage.removeItem(key));
    } catch {
        // Nothing to forget where storage is off.
    }
}
