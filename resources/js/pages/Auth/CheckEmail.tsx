import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { VerificationHelp, type Sender } from '../../components/VerificationHelp';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function CheckEmail({ maskedEmail, sender }: { maskedEmail: string; sender: Sender }) {
    const t = useT();

    return (
        <>
            <h1 className="title-page label-icon">
                <AppIcon name="mail-check" />
                {t('auth.check_email')}
            </h1>
            <p className="wrap-anywhere">{t('auth.check_email_sent', { email: maskedEmail })}</p>
            <p>{t('auth.check_email_text')}</p>
            <VerificationHelp sender={sender} address={maskedEmail} owner={false} />
            <p className="flex flex-col items-start gap-1">
                <Link href="/login" className="link">
                    <AppIcon name="login" />
                    {t('auth.check_email_login')}
                </Link>
                <Link href="/forgot-password" className="link">
                    <AppIcon name="lock" />
                    {t('auth.forgot_password')}
                </Link>
                <Link href="/register" className="link">
                    <AppIcon name="edit" />
                    {t('auth.check_email_fix')}
                </Link>
            </p>
        </>
    );
}

CheckEmail.layout = inGuest((_, t) => ({ title: t('auth.check_email'), variant: 'focused' }));
