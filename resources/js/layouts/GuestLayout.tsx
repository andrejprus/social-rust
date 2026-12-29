import { Head, Link, usePage } from '@inertiajs/react';
import { useRef, type ReactNode } from 'react';

import { Logo, ThemeIcon } from '../components/icons';
import { PageBody } from '../components/Loading';
import { Toaster } from '../components/Toaster';
import { Tooltip } from '../components/Tooltip';
import { buttonClass, Status } from '../components/ui';
import { usePageFade } from '../lib/fade';
import { useT } from '../lib/i18n';
import { toggleTheme } from '../lib/theme';

interface Props {
    title: string;
    /**
     * `entry` introduces the product beside a sign-in or sign-up card, `focused` asks for one
     * thing without distraction, `document` is a page to read and must not look like a form.
     */
    variant?: 'entry' | 'focused' | 'document';
    children: ReactNode;
}

export default function GuestLayout({ title, variant = 'entry', children }: Props) {
    const t = useT();
    const { name, user } = usePage().props;
    // Beside the sign-in card the brand stays; elsewhere the whole page under the bar changes.
    const entryCard = useRef<HTMLDivElement>(null);
    const main = useRef<HTMLElement>(null);
    usePageFade(variant === 'entry' ? entryCard : main);

    const theme = (
        <Tooltip text={t('theme.toggle')} align="end" className={variant === 'entry' ? 'guest-corner' : ''}>
            <button type="button" onClick={toggleTheme} aria-label={t('theme.toggle')} className="btn-round">
                <ThemeIcon />
            </button>
        </Tooltip>
    );
    const card = (
        <div ref={entryCard} className="card-body guest-card">
            <Status />
            <PageBody>{children}</PageBody>
        </div>
    );

    return (
        <>
            <Head title={title} />

            {variant === 'entry' ? (
                <>
                    {theme}
                    <main className="guest">
                        <div className="guest-brand">
                            <p className="guest-wordmark">
                                <Logo large />
                                {name}
                            </p>
                            <p className="guest-tagline">{t('brand.tagline')}</p>
                        </div>
                        {card}
                    </main>
                </>
            ) : (
                <>
                    <header className="guest-bar">
                        <div className="guest-bar-row">
                            <Link href="/" className="guest-home">
                                <Logo />
                                <span className="max-sm:sr-only">{name}</span>
                            </Link>
                            <div className="flex items-center gap-2">
                                {variant === 'document' && !user && (
                                    <>
                                        <Link href="/login" className={buttonClass('secondary')}>
                                            {t('auth.login')}
                                        </Link>
                                        <Link href="/register" className={`${buttonClass()} max-sm:hidden`}>
                                            {t('auth.create_account')}
                                        </Link>
                                    </>
                                )}
                                {theme}
                            </div>
                        </div>
                    </header>
                    <main ref={main} className={`guest-page ${variant === 'focused' ? 'guest-focused' : ''}`}>
                        {variant === 'focused' ? card : <PageBody>{children}</PageBody>}
                    </main>
                </>
            )}
            <Toaster />
        </>
    );
}
