import { Link } from '@inertiajs/react';

import { buttonClass } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function ResetLinkExpired({ used = false }: { used?: boolean }) {
    const t = useT();
    const title = t(used ? 'password.used_title' : 'password.expired_title');

    return (
        <GuestLayout title={title}>
            <h1 className="text-xl font-bold">{title}</h1>
            <p className="muted">{t(used ? 'password.used_text' : 'password.expired_text')}</p>
            <Link href="/forgot-password" className={`${buttonClass()} w-full`}>
                {t('password.send_link')}
            </Link>
            {used && (
                <p className="text-center">
                    <Link href="/login" className="link">
                        {t('auth.back_to_login')}
                    </Link>
                </p>
            )}
        </GuestLayout>
    );
}
