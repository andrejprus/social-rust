import { Head, Link, router } from '@inertiajs/react';
import { useRef } from 'react';

import { AppIcon } from '../components/AppIcon';
import { Logo } from '../components/icons';
import { ForbiddenState } from '../components/States';
import { Button, buttonClass } from '../components/ui';
import { usePageFade } from '../lib/fade';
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
    const main = useRef<HTMLElement>(null);
    usePageFade(main);

    const home = (
        <Link href="/" className={buttonClass('secondary')}>
            <AppIcon name="home" />
            {t('nav.home')}
        </Link>
    );

    return (
        <main ref={main} className="error-page">
            <Head title={text} />
            <Logo large />
            <h1 className="text-3xl font-bold">{error.status}</h1>
            {error.status === 403 ? (
                <ForbiddenState text={text}>{home}</ForbiddenState>
            ) : (
                <>
                    <p role="alert" className="max-w-sm text-lg">
                        {text}
                    </p>
                    <div className="flex flex-wrap justify-center gap-2">
                        {error.status !== 404 && (
                            <Button type="button" icon="refresh" onClick={() => router.reload()}>
                                {t('state.retry')}
                            </Button>
                        )}
                        {home}
                    </div>
                </>
            )}
        </main>
    );
}
