import { Link, usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import { AppIcon } from '../components/AppIcon';
import { UndoPublication } from '../components/posts/UndoPublication';
import { Avatar, buttonClass, EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT } from '../lib/i18n';

export default function Home({ published = null }: { published?: { id: string; undoUntil: string | null } | null }) {
    const t = useT();
    const user = usePage().props.user!;
    const notice = useRef<HTMLElement>(null);

    // After publishing the reader lands back here, on what just happened.
    useEffect(() => {
        notice.current?.focus();
    }, [published?.id]);

    return (
        <AppLayout title={t('nav.home')} endless>
            {published && (
                <section ref={notice} tabIndex={-1} className="card-body form-stack" aria-label={t('posts.published')}>
                    <p className="label-icon">
                        <AppIcon name="success" />
                        {t('posts.published')}
                    </p>
                    <div className="flex flex-wrap items-start gap-2">
                        <Link href={`/posts/${published.id}`} className={buttonClass('secondary')}>
                            <AppIcon name="reveal" />
                            {t('posts.open')}
                        </Link>
                        {published.undoUntil && <UndoPublication post={published.id} until={published.undoUntil} />}
                    </div>
                </section>
            )}
            <section className="card-body form-stack">
                <div className="flex items-center gap-3">
                    <Avatar user={user} />
                    <h1 className="min-w-0 truncate font-semibold">{t('home.welcome', { name: user.firstName })}</h1>
                </div>
                {user.verified ? (
                    <div className="flex flex-wrap gap-2">
                        <Link href="/posts/create?from=/feed" className={`${buttonClass()} flex-1`}>
                            <AppIcon name="edit" />
                            {t('posts.launcher')}
                        </Link>
                        <Link href="/posts" className={buttonClass('secondary')}>
                            <AppIcon name="posts" />
                            {t('posts.yours')}
                        </Link>
                    </div>
                ) : (
                    <p className="muted">{t('posts.confirm_first')}</p>
                )}
            </section>
            <EmptyState icon="posts" title={t('home.empty_title')} text={t('home.empty_text')}>
                {!user.avatarUrl && (
                    <Link href="/settings/profile" className={`${buttonClass('secondary')} mt-4`}>
                        <AppIcon name="photo" />
                        {t('home.add_photo')}
                    </Link>
                )}
            </EmptyState>
        </AppLayout>
    );
}
