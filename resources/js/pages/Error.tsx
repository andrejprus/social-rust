import { Head, Link } from '@inertiajs/react';

import { Logo } from '../components/icons';
import { buttonClass } from '../components/ui';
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
        <main className="error-page">
            <Head title={text} />
            <Logo large />
            <h1 className="text-3xl font-bold">{error.status}</h1>
            <p className="muted">{text}</p>
            <Link href="/" className={buttonClass()}>
                {t('nav.home')}
            </Link>
        </main>
    );
}
