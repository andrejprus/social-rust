import { usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

/**
 * A message the server wrote in one language, put into another. The server's sentences come from
 * the same files as the page's, so the sentence is found by its pattern and filled in again. What
 * is not found is left as it is.
 */
export function retranslate(message: string, from: Record<string, unknown>, to: Record<string, unknown>): string {
    for (const [key, template] of Object.entries(from)) {
        const next = to[key];
        if (typeof template !== 'string' || typeof next !== 'string' || !template) continue;

        const names: string[] = [];
        const pattern = template
            .split(/(:[a-z_]+)/)
            .map((part) => {
                if (/^:[a-z_]+$/.test(part)) {
                    names.push(part.slice(1));
                    return '(.+?)';
                }
                return part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
            })
            .join('');
        const found = new RegExp(`^${pattern}$`, 'u').exec(message);
        if (!found) continue;

        // A placeholder filled with a translated word, such as a field's name, is put over too.
        return names.reduce(
            (text, name, at) => text.replaceAll(`:${name}`, () => word(found[at + 1]!, from, to)),
            next,
        );
    }

    return message;
}

function word(value: string, from: Record<string, unknown>, to: Record<string, unknown>): string {
    const key = Object.keys(from).find((candidate) => from[candidate] === value);
    const next = key === undefined ? undefined : to[key];

    return typeof next === 'string' && next ? next : value;
}

/** Keeps the errors already on screen in the language of the page. */
export function useRetranslatedErrors<Field extends string>(
    errors: Partial<Record<Field, string>>,
    setError: (field: Field, message: string) => void,
) {
    const { translations } = usePage().props;
    const before = useRef(translations);

    useEffect(() => {
        const from = before.current;
        if (from === translations) return;
        before.current = translations;
        for (const [field, message] of Object.entries(errors) as [Field, string][]) {
            setError(field, retranslate(message, from, translations));
        }
    }, [translations]);
}
