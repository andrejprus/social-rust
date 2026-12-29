import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { buttonClass, EmptyState } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { forAnyone } from '../../layouts/frames';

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

    return user ? <>{content}</> : <>{content}</>;
}

Unavailable.layout = forAnyone((_, t) => ({ title: t('posts.gone_title') }));
