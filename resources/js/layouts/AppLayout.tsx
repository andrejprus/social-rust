import { Head } from '@inertiajs/react';
import { useRef, type ReactNode } from 'react';

import { AppHeader } from '../components/AppHeader';
import { AppIcon } from '../components/AppIcon';
import { Breadcrumbs } from '../components/Breadcrumbs';
import { PageBody } from '../components/Loading';
import { Sidebar } from '../components/Sidebar';
import { CompactFooter, SiteFooter } from '../components/SiteFooter';
import { Toaster } from '../components/Toaster';
import { Status } from '../components/ui';
import { usePageFade } from '../lib/fade';
import { useT } from '../lib/i18n';

interface Props {
    title: string;
    children: ReactNode;
    /** Pages such as settings and the profile take the whole width. */
    sidebars?: boolean;
    /** A list that keeps loading: its footer links live beside it, not under it. */
    endless?: boolean;
    /** A further class of the main column, where a screen needs it wider. */
    mainClass?: string;
}

export default function AppLayout({ title, children, sidebars = true, endless = false, mainClass = '' }: Props) {
    const t = useT();
    const main = useRef<HTMLElement>(null);
    usePageFade(main);

    return (
        <>
            <Head title={title} />
            <AppHeader endless={endless} />

            <div className="shell">
                {sidebars && <Sidebar />}

                <main ref={main} className={`${sidebars ? 'feed' : 'page-wide'} ${mainClass}`}>
                    <Breadcrumbs title={title} />
                    <Status />
                    <PageBody>{children}</PageBody>
                </main>

                {sidebars && (
                    <aside className="sidebar xl:block">
                        <h2 className="rail-title">
                            <AppIcon name="friends" />
                            {t('contacts.title')}
                        </h2>
                        <p className="muted mt-1 px-2">{t('contacts.empty')}</p>
                        {endless && <CompactFooter className="rail-footer" />}
                    </aside>
                )}
            </div>
            {/* An endless list is never scrolled past; the rail and the account menu carry its links. */}
            {!endless && <SiteFooter />}
            <Toaster />
        </>
    );
}
