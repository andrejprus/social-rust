import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function CheckEmail() {
    const t = useT();

    return (
        <GuestLayout title={t('auth.check_email')} variant="focused">
            <h1 className="title-page">{t('auth.check_email')}</h1>
            <p>{t('auth.check_email_text')}</p>
            <Link href="/login" className="link">
                <AppIcon name="login" />
                {t('auth.login')}
            </Link>
        </GuestLayout>
    );
}
