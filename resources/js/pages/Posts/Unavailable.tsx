import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { buttonClass, EmptyState } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

/** That there is nothing to see any more, at most with why, and no more than that. */
export default function Unavailable({
    reason,
    replacement,
}: {
    reason?: 'archived' | 'deleted' | 'ended' | null;
    /** The newer post an ended one points to. */
    replacement?: string | null;
}) {
    const t = useT();
    const { user } = usePage().props;
    const content = (
        <EmptyState
            icon="forbidden"
            title={t('posts.gone_title')}
            text={t(reason ? `posts.gone_${reason}` : 'posts.gone_text')}
        >
            {replacement && (
                <Link href={`/posts/${replacement}`} className={buttonClass()}>
                    <AppIcon name="posts" />
                    {t('posts.gone_replacement')}
                </Link>
            )}
        </EmptyState>
    );

    return user ? (
        <AppLayout title={t('posts.gone_title')}>{content}</AppLayout>
    ) : (
        <GuestLayout title={t('posts.gone_title')} variant="document">
            {content}
        </GuestLayout>
    );
}
