import { Head, Link } from '@inertiajs/react';

import { Logo } from '../components/icons';
import { buttonClass, mutedClass } from '../components/ui';
import { useT, type Key } from '../lib/i18n';

const known: Record<number, Key> = {
    403: 'error.403',
    404: 'error.404',
    419: 'error.419',
    429: 'error.429',
    500: 'error.500',
    503: 'error.503',
};

export default function Error({ error }: { error: { status: number; message: string } }) {
    const t = useT();
    const text = t(known[error.status] ?? 'error.generic');

    return (
        <main className="flex min-h-screen flex-col items-center justify-center gap-4 bg-zinc-100 px-6 text-center text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
            <Head title={text} />
            <Logo className="h-14 w-14" />
            <h1 className="text-3xl font-bold">{error.status}</h1>
            <p className={mutedClass}>{text}</p>
            <Link href="/" className={buttonClass()}>
                {t('nav.home')}
            </Link>
        </main>
    );
}
