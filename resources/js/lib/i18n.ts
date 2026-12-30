import { usePage } from '@inertiajs/react';

import type en from '../../../lang/en.json';
import type locales from '../../../lang/locales.json';

/** An interface language on offer. */
export type Locale = keyof typeof locales;

export type Key = keyof typeof en;

export type Translate = (key: Key, params?: Record<string, string | number>) => string;

/** Translates with the strings the server shares from `lang/<locale>.json`. */
export const translator =
    (translations: Record<string, unknown>): Translate =>
    (key, params = {}) => {
        const message = translations[key];
        let text = typeof message === 'string' && message !== '' ? message : key;

        for (const [name, value] of Object.entries(params)) {
            text = text.replaceAll(`:${name}`, String(value));
        }

        return text;
    };

export function useT(): Translate {
    return translator(usePage().props.translations);
}
