import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import { Avatar, buttonClass, EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT } from '../lib/i18n';

export default function Home() {
    const t = useT();
    const user = usePage().props.user!;

    return (
        <AppLayout title={t('nav.home')} endless>
            <section className="card-body flex items-center gap-3">
                <Avatar user={user} />
                <div className="min-w-0">
                    <h1 className="truncate font-semibold">{t('home.welcome', { name: user.firstName })}</h1>
                    <p className="muted">{t('home.posting_unavailable')}</p>
                </div>
            </section>
            <EmptyState icon="posts" title={t('home.empty_title')} text={t('home.empty_text')}>
                {!user.avatarUrl && (
                    <Link href="/settings/profile" className={`${buttonClass('secondary')} mt-4`}>
                        <AppIcon name="photo" />
                        {t('home.add_photo')}
                    </Link>
                )}
            </EmptyState>
        </AppLayout>
    );
}
