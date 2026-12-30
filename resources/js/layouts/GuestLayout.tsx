import { Head, usePage } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { Breadcrumbs } from '../components/Breadcrumbs';
import { GuestHeader } from '../components/GuestHeader';
import { SessionWatch } from '../components/SessionWatch';
import { PageBody } from '../components/Loading';
import { CompactFooter, SiteFooter } from '../components/SiteFooter';
import { Toaster } from '../components/Toaster';
import { Status } from '../components/ui';
import { usePageFade } from '../lib/fade';
import { forgetFormerFollows } from '../lib/formerFollows';
import { forgetHeldPictures } from '../lib/heldPictures';
import { useT } from '../lib/i18n';

export interface GuestFrame {
    title: string;
    /**
     * `entry` introduces the product beside a sign-in or sign-up card, `focused` asks for one
     * thing without distraction, `document` is a page to read and must not look like a form.
     */
    variant?: 'entry' | 'focused' | 'document';
}

interface Props extends GuestFrame {
    children: ReactNode;
}

export default function GuestLayout({ title, variant = 'entry', children }: Props) {
    const t = useT();
    const { name, user } = usePage().props;
    // Signing out leaves a guest page: private lists kept in the browser go there.
    useEffect(() => {
        if (!user) {
            forgetFormerFollows();
            forgetHeldPictures();
        }
    }, [user]);
    // Beside the sign-in card the brand stays; elsewhere the whole page under the bar changes.
    const entryCard = useRef<HTMLDivElement>(null);
    const main = useRef<HTMLElement>(null);
    usePageFade(variant === 'entry' ? entryCard : main);

    const card = (
        <div ref={entryCard} className="card-body guest-card">
            <Status />
            <PageBody>{children}</PageBody>
        </div>
    );

    return (
        <div className="guest-shell">
            <Head title={title} />
            <GuestHeader quiet={variant !== 'document'} />
            <SessionWatch />

            {variant === 'entry' ? (
                <main className="guest">
                    <div className="guest-brand">
                        <p className="guest-wordmark">{name}</p>
                        <p className="guest-tagline">{t('brand.tagline')}</p>
                    </div>
                    {card}
                </main>
            ) : (
                <main ref={main} className={`guest-page ${variant === 'focused' ? 'guest-focused' : ''}`}>
                    {variant === 'document' && <Breadcrumbs title={title} />}
                    {variant === 'focused' ? card : <PageBody>{children}</PageBody>}
                </main>
            )}
            {variant === 'focused' ? <CompactFooter /> : <SiteFooter />}
            <Toaster />
        </div>
    );
}
