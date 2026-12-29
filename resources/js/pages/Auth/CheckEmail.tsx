import { Link } from '@inertiajs/react';

import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function CheckEmail() {
    const t = useT();

    return (
        <GuestLayout title={t('auth.check_email')}>
            <h1 className="text-xl font-bold">{t('auth.check_email')}</h1>
            <p>{t('auth.check_email_text')}</p>
            <Link href="/login" className="link">
                {t('auth.login')}
            </Link>
        </GuestLayout>
    );
}
