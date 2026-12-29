import { Link } from '@inertiajs/react';

import { buttonClass } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ResetLinkExpired() {
    const t = useT();

    return (
        <GuestLayout title={t('password.expired_title')}>
            <h1 className="text-xl font-bold">{t('password.expired_title')}</h1>
            <p className="muted">{t('password.expired_text')}</p>
            <Link href="/forgot-password" className={`${buttonClass()} w-full`}>
                {t('password.send_link')}
            </Link>
        </GuestLayout>
    );
}
