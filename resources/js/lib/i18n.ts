import { usePage } from '@inertiajs/react';

import type en from '../../../lang/en.json';

export type Key = keyof typeof en;

/** Translates with the strings the server shares from `lang/<locale>.json`. */
export function useT() {
    const { translations } = usePage().props;

    return (key: Key, params: Record<string, string | number> = {}): string => {
        const message = translations[key];
        let text = typeof message === 'string' && message !== '' ? message : key;

        for (const [name, value] of Object.entries(params)) {
            text = text.replaceAll(`:${name}`, String(value));
        }

        return text;
    };
}
