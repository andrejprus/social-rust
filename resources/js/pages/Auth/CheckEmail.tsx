import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function CheckEmail() {
    const t = useT();

    return (
        <>
            <h1 className="title-page">{t('auth.check_email')}</h1>
            <p>{t('auth.check_email_text')}</p>
            <Link href="/login" className="link">
                <AppIcon name="login" />
                {t('auth.login')}
            </Link>
        </>
    );
}

CheckEmail.layout = inGuest((_, t) => ({ title: t('auth.check_email'), variant: 'focused' }));
