/**
 * Requests that stay on the page: suggestions, checks and saves. They go through Inertia's
 * `useHttp`, which sends the CSRF token by itself.
 */
import { useHttp } from '@inertiajs/react';
import { useEffect, useMemo, useRef } from 'react';

import type { Answer } from './send';

type Empty = Record<string, never>;

/**
 * Asks and reads. Asking again gives up the request before, so an older answer never lands
 * over a newer one; the answer given up is never heard of.
 */
export function useLookup() {
    const http = useHttp<Empty>({});
    const latest = useRef(http);
    latest.current = http;
    const turn = useRef(0);
    const lookup = useMemo(() => {
        const cancel = () => {
            turn.current += 1;
            latest.current.cancel();
        };

        return {
            cancel,
            get: <T>(url: string) =>
                new Promise<T>((resolve, reject) => {
                    cancel();
                    const asked = turn.current;
                    // A refused request resolves with nothing instead of rejecting.
                    latest.current.get(url).then(
                        (data) => {
                            if (asked !== turn.current) return;
                            if (data === undefined) reject(new Error(url));
                            else resolve(data as T);
                        },
                        (error: unknown) => {
                            if (asked === turn.current) reject(error);
                        },
                    );
                }),
        };
    }, []);
    useEffect(() => lookup.cancel, [lookup]);

    return lookup;
}

/**
 * Sends a change and tells how it was answered. It is not given up when the page is left:
 * what was typed should arrive.
 */
export function useSave() {
    const http = useHttp<Empty>({});
    const latest = useRef(http);
    latest.current = http;

    return useMemo(
        () => ({
            send: async <T>(method: 'POST' | 'PUT', url: string, body: object): Promise<Answer<T>> => {
                let refused: Record<string, string[]> | null = null;
                latest.current.transform(() => body as Empty);
                try {
                    const data = await latest.current[method === 'POST' ? 'post' : 'put'](url, {
                        onError: (errors) => {
                            refused = Object.fromEntries(
                                Object.entries(errors).map(([field, message]) => [field, [String(message)]]),
                            );
                        },
                    });

                    return refused ? { status: 422, data: { errors: refused } as T } : { status: 200, data: data as T };
                } catch (error) {
                    const response = (error as { response?: { status: number; data: string } }).response;
                    if (!response) throw error;
                    let data: T | null = null;
                    try {
                        data = JSON.parse(response.data) as T;
                    } catch {
                        // An error page of a server in front, not an answer of the application.
                    }

                    return { status: response.status, data };
                }
            },
        }),
        [],
    );
}
