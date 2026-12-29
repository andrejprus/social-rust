import { Link } from '@inertiajs/react';

import GuestLayout from '../layouts/GuestLayout';
import { useT } from '../lib/i18n';

export default function Document({ document, version }: { document: 'terms' | 'privacy'; version: string }) {
    const t = useT();

    return (
        <GuestLayout title={t(`document.${document}`)}>
            <h1 className="text-xl font-bold">{t(`document.${document}`)}</h1>
            <p className="muted">{t('document.placeholder', { version })}</p>
            <p>{t(`document.${document}_text`)}</p>
            <Link href="/register" className="link">
                {t('auth.create_account')}
            </Link>
        </GuestLayout>
    );
}
