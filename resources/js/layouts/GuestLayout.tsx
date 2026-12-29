import { Head, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Icon, Logo } from '../components/icons';
import { Card, Status } from '../components/ui';
import { useT } from '../lib/i18n';
import { useTheme } from '../lib/theme';

/** Brand on the left, one card on the right; stacked on small screens. */
export default function GuestLayout({ title, children }: { title: string; children: ReactNode }) {
    const t = useT();
    const theme = useTheme();
    const { name } = usePage().props;

    return (
        <div className="min-h-screen bg-zinc-100 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
            <Head title={title} />

            <button
                type="button"
                onClick={theme.toggle}
                aria-label={t('theme.toggle')}
                aria-pressed={theme.dark}
                className="absolute top-3 right-3 flex h-11 w-11 items-center justify-center rounded-full hover:bg-black/5 dark:hover:bg-white/10"
            >
                <Icon name={theme.dark ? 'sun' : 'moon'} />
            </button>

            <main className="mx-auto grid min-h-screen max-w-5xl content-center items-center gap-8 px-4 py-14 lg:grid-cols-[1fr_26rem]">
                <div className="text-center lg:text-left">
                    <div className="flex items-center justify-center gap-3 lg:justify-start">
                        <Logo className="h-12 w-12 lg:h-16 lg:w-16" />
                        <span className="text-4xl font-extrabold tracking-tight text-orange-700 lg:text-6xl dark:text-orange-500">
                            {name}
                        </span>
                    </div>
                    <p className="mt-4 text-lg lg:max-w-md lg:text-2xl lg:leading-snug">{t('brand.tagline')}</p>
                </div>

                <Card className="space-y-4 p-5">
                    <Status />
                    {children}
                </Card>
            </main>
        </div>
    );
}
