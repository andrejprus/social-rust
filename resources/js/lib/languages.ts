/** Each language by the name its own speakers give it, which is not translated. */
const OWN_NAMES: Record<string, string> = {
    en: 'English',
    lt: 'Lietuvių',
    lv: 'Latviešu',
    et: 'Eesti',
    pl: 'Polski',
    de: 'Deutsch',
    fr: 'Français',
    es: 'Español',
    ru: 'Русский',
    uk: 'Українська',
};

export const ownName = (code: string) => OWN_NAMES[code] ?? code;
