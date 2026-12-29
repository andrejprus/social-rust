import { Head, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Logo, ThemeIcon } from '../components/icons';
import { Toaster } from '../components/Toaster';
import { Tooltip } from '../components/Tooltip';
import { Status } from '../components/ui';
import { useT } from '../lib/i18n';
import { toggleTheme } from '../lib/theme';

/** Brand on the left, one card on the right; stacked on small screens. */
export default function GuestLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const { name } = usePage().props;

    return (
        <>
            <Head title={title} />

            <Tooltip text={t('theme.toggle')} align="end" className="guest-corner">
                <button type="button" onClick={toggleTheme} aria-label={t('theme.toggle')} className="btn-round">
                    <ThemeIcon />
                </button>
            </Tooltip>

            <main className="guest">
                <div className="text-center lg:text-left">
                    <div className="flex items-center justify-center gap-3 lg:justify-start">
                        <Logo large />
                        <span className="text-4xl font-extrabold tracking-tight text-orange-700 lg:text-6xl dark:text-orange-500">
                            {name}
                        </span>
                    </div>
                    <p className="mt-4 text-lg lg:max-w-md lg:text-2xl lg:leading-snug">{t('brand.tagline')}</p>
                </div>

                <div className="guest-card">
                    <Status />
                    {children}
                </div>
            </main>
            <Toaster />
        </>
    );
}
