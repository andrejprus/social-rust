import { usePage } from '@inertiajs/react';

import type en from '../../../lang/en.json';
import type locales from '../../../lang/locales.json';

/** An interface language on offer. */
export type Locale = keyof typeof locales;

export type Key = keyof typeof en;

export type Translate = (key: Key, params?: Record<string, string | number>) => string;

/**
 * The plural form of `message` for the number it speaks of: `count`, or the first number passed.
 * Which categories a language has is the Unicode rule the browser knows.
 */
function form(message: unknown, locale: string, params: Record<string, string | number>): string {
    if (typeof message === 'string') return message;
    if (typeof message !== 'object' || message === null) return '';

    const forms = message as Record<string, string>;
    const count = Number(params.count ?? Object.values(params).find((value) => typeof value === 'number'));
    const category = Number.isFinite(count) ? new Intl.PluralRules(locale.replace('_', '-')).select(count) : 'other';

    return forms[`=${count}`] ?? forms[category] ?? forms.other ?? '';
}

/** Translates with the strings the server shares from `lang/<locale>.json`. */
export const translator =
    (translations: Record<string, unknown>, locale = 'en'): Translate =>
    (key, params = {}) => {
        let text = form(translations[key], locale, params) || key;

        for (const [name, value] of Object.entries(params)) {
            text = text.replaceAll(`:${name}`, String(value));
        }

        return text;
    };

export function useT(): Translate {
    const { translations, locale } = usePage().props;

    return translator(translations, locale);
}
