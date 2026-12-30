import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function CheckEmail({ email }: { email: string | null }) {
    const t = useT();

    return (
        <>
            <h1 className="title-page">{t('auth.check_email')}</h1>
            {email && <p className="break-words">{t('auth.check_email_sent', { email })}</p>}
            <p>{t('auth.check_email_text')}</p>
            <Link href="/login" className="link">
                <AppIcon name="login" />
                {t('auth.check_email_again')}
            </Link>
        </>
    );
}

CheckEmail.layout = inGuest((_, t) => ({ title: t('auth.check_email'), variant: 'focused' }));
