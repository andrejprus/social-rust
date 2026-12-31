import { router, usePage } from '@inertiajs/react';
import { useEffect } from 'react';

import { useT } from '../lib/i18n';
import { Menu } from './Menu';

/** The language of the interface, each named in itself. Only the choice is sent. */
export function LanguageSwitcher() {
    const t = useT();
    const { locale, direction } = usePage().props;
    const locales: Record<string, string> | undefined = usePage().props.locales;

    // A visit that stays on the page raises no `navigate`, so the document is told here.
    useEffect(() => {
        document.documentElement.lang = String(locale).replace('_', '-');
        document.documentElement.dir = direction;
    }, [locale, direction]);

    if (!locales || Object.keys(locales).length < 2) return null;

    return (
        <Menu
            label={`${t('language.choose')}: ${locales[locale] ?? locale}`}
            icon="language"
            trigger={<span lang={locale}>{locales[locale] ?? locale}</span>}
            triggerClass="btn btn-secondary guest-action language-trigger"
            panelClass="popover-end"
            items={Object.entries(locales).map(([code, name]) => ({
                label: name,
                icon: code === locale ? 'check' : 'language',
                current: code === locale ? 'true' : undefined,
                // A newer choice cancels the visit of an older one, so the last one wins.
                onSelect: () => {
                    if (code !== locale) {
                        router.post(
                            '/register/locale',
                            { locale: code },
                            { preserveState: true, preserveScroll: true },
                        );
                    }
                },
            }))}
        />
    );
}
