import { Head, Link, usePage } from '@inertiajs/react';
import { useRef, type ReactNode } from 'react';

import { AppHeader } from '../components/AppHeader';
import { AppIcon } from '../components/AppIcon';
import { PageBody } from '../components/Loading';
import { CompactFooter, SiteFooter } from '../components/SiteFooter';
import { Toaster } from '../components/Toaster';
import { Avatar, Status } from '../components/ui';
import { usePageFade } from '../lib/fade';
import { useT, type Key } from '../lib/i18n';
import { currentOf } from '../lib/nav';

interface Props {
    title: string;
    children: ReactNode;
    /** Pages such as settings and the profile take the whole width. */
    sidebars?: boolean;
    /** A list that keeps loading: its footer links live beside it, not under it. */
    endless?: boolean;
}

export default function AppLayout({ title, children, sidebars = true, endless = false }: Props) {
    const t = useT();
    const { url, props } = usePage();
    const user = props.user!;
    const { service, context } = props.navigation;
    const main = useRef<HTMLElement>(null);
    usePageFade(main);

    return (
        <>
            <Head title={title} />
            <AppHeader endless={endless} />

            <div className="shell">
                {sidebars && (
                    <aside className="sidebar lg:block">
                        <Link href={user.handle ? `/profiles/${user.id}` : '/onboarding'} className="nav-row">
                            <Avatar user={user} className="avatar-small" />
                            <span className="truncate">{user.name}</span>
                        </Link>
                        {context && (
                            <Link href={context.path} className="nav-row">
                                <AppIcon name={context.icon} className="nav-icon" />
                                <span className="truncate">{t('context.acting_as')}</span>
                            </Link>
                        )}
                        {service.map((item) => (
                            <Link
                                key={item.key}
                                href={item.path}
                                aria-current={currentOf(url, item.path)}
                                className="nav-row"
                            >
                                <AppIcon name={item.icon} className="nav-icon" />
                                {t(`nav.${item.key}` as Key)}
                            </Link>
                        ))}
                    </aside>
                )}

                <main ref={main} className={sidebars ? 'feed' : 'page-wide'}>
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
