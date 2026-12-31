// Stops the build when a language of `lang/locales.json` has no file or misses a string that
// English has.
import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const project = fileURLToPath(new URL('../', import.meta.url));

const isObject = (value) => typeof value === 'object' && value !== null && !Array.isArray(value);

/** A translation is text, or plural forms of which `other` is the one always needed. */
const translated = (value) => Boolean(isObject(value) ? value.other : typeof value === 'string' && value);

/** The `:names` a text or any of its plural forms fills in. */
const placeholders = (value) =>
    [...new Set(Object.values(isObject(value) ? value : { value }).flatMap((text) => text.match(/:[a-z_]+/g) ?? []))]
        .sort((a, b) => a.localeCompare(b))
        .join(' ');

/** The plural categories whole numbers can fall in, which a plural translation must have. */
const categories = (locale) => {
    const rules = new Intl.PluralRules(locale);
    return [...new Set([...Array(1000).keys()].map((count) => rules.select(count)).concat('other'))];
};

export async function problems(root = project) {
    const read = async (name) => {
        const value = JSON.parse(await readFile(join(root, 'lang', name), 'utf8'));
        if (!isObject(value)) throw new Error('not an object');
        return value;
    };
    const found = [];
    const load = (name) =>
        read(name).catch((error) => {
            found.push(`lang/${name}: ${error.message}`);
            return null;
        });

    const offered = await load('locales.json');
    const english = await load('en.json');
    if (!offered || !english) return found;

    if (!Object.hasOwn(offered, 'en')) found.push('lang/locales.json: English, the fallback, is not listed');

    for (const [locale, name] of Object.entries(offered)) {
        if (typeof name !== 'string' || !name) found.push(`lang/locales.json: ${locale} needs its own name`);
        const strings = await load(`${locale}.json`);
        if (!strings) continue;
        // The framework's own texts are their keys, so English may leave those unfilled.
        const missing = Object.keys(english).filter(
            (key) =>
                !(Object.hasOwn(strings, key) && (translated(strings[key]) || (locale === 'en' && key.includes(' ')))),
        );
        if (missing.length > 0) {
            found.push(`lang/${locale}.json: ${missing.length} missing, such as ${missing.slice(0, 10).join(', ')}`);
        }
        if (locale === 'en') continue;
        const wrong = Object.keys(english).filter((key) => {
            const value = strings[key];
            if (!Object.hasOwn(strings, key) || !translated(value)) return false;
            // The framework's own texts have no English value: their key is the English.
            const source = translated(english[key]) ? english[key] : key;
            return (
                placeholders(value) !== placeholders(source) ||
                (isObject(value) && categories(locale).some((category) => !value[category]))
            );
        });
        if (wrong.length > 0) {
            found.push(`lang/${locale}.json: placeholders or plural forms differ in ${wrong.slice(0, 10).join(', ')}`);
        }
    }

    return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    const found = await problems();
    if (found.length > 0) {
        console.error(found.join('\n'));
        process.exit(1);
    }
}
