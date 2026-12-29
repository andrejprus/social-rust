import { Link } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import GuestLayout from '../layouts/GuestLayout';
import { useT } from '../lib/i18n';

export default function Document({ document, version }: { document: 'terms' | 'privacy'; version: string }) {
    const t = useT();

    return (
        <GuestLayout title={t(`document.${document}`)} variant="document">
            <article className="card-body document">
                <h1 className="title-page">{t(`document.${document}`)}</h1>
                <p className="muted">{t('document.placeholder', { version })}</p>
                <p>{t(`document.${document}_text`)}</p>
                <Link href="/register" className="link">
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </Link>
            </article>
        </GuestLayout>
    );
}
