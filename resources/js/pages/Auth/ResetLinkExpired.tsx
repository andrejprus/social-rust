import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { buttonClass } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';

export default function ResetLinkExpired({ used = false }: { used?: boolean }) {
    const t = useT();
    const title = t(used ? 'password.used_title' : 'password.expired_title');

    return (
        <>
            <h1 className="title-page label-icon">
                <AppIcon name="mail-forward" />
                {title}
            </h1>
            <p className="muted">{t(used ? 'password.used_text' : 'password.expired_text')}</p>
            <Link href="/forgot-password" className={`${buttonClass()} w-full`}>
                <AppIcon name="send" />
                {t('password.send_link')}
            </Link>
            {used && (
                <p className="text-center">
                    <Link href="/login" className="link gap-1.5">
                        <AppIcon name="back" />
                        {t('auth.back_to_login')}
                    </Link>
                </p>
            )}
        </>
    );
}

ResetLinkExpired.layout = inGuest<{ used?: boolean }>(({ used }, t) => ({
    title: t(used ? 'password.used_title' : 'password.expired_title'),
    variant: 'focused',
}));
