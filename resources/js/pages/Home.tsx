import { Link, usePage } from '@inertiajs/react';

import { Avatar, buttonClass, Card, EmptyState, mutedClass } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT } from '../lib/i18n';

export default function Home() {
    const t = useT();
    const user = usePage().props.user!;

    return (
        <AppLayout title={t('nav.home')}>
            <Card className="flex items-center gap-3 p-4">
                <Avatar user={user} />
                <div className="min-w-0">
                    <h1 className="truncate font-semibold">{t('home.welcome', { name: user.firstName })}</h1>
                    <p className={mutedClass}>{t('home.posting_unavailable')}</p>
                </div>
            </Card>
            <EmptyState title={t('home.empty_title')} text={t('home.empty_text')}>
                {!user.avatarUrl && (
                    <Link href="/settings/profile" className={`${buttonClass('secondary')} mt-4`}>
                        {t('home.add_photo')}
                    </Link>
                )}
            </EmptyState>
        </AppLayout>
    );
}
