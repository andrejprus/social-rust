import { Link } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { coauthorIcons, type CoauthorState } from '../../components/posts/CoauthorCard';
import { Avatar, EmptyState } from '../../components/ui';
import PostsLayout from '../../layouts/PostsLayout';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';

export default function Coauthoring({
    shared,
}: {
    shared: { id: string; excerpt: string; author: PersonSummary; state: CoauthorState }[];
}) {
    const t = useT();

    return (
        <PostsLayout title={t('posts.coauthoring')}>
            {shared.length === 0 ? (
                <EmptyState icon="friends" title={t('coauthors.empty_title')} text={t('coauthors.empty_text')} />
            ) : (
                <ul className="rows card-body">
                    {shared.map((post) => (
                        <li key={post.id} className="row flex-wrap">
                            <Avatar user={post.author} className="avatar-small" />
                            <div className="min-w-0 flex-1">
                                <Link href={`/posts/${post.id}`} className="link break-words">
                                    {post.excerpt || t('posts.no_words')}
                                </Link>
                                <p className="muted break-words">{t('posts.by', { name: post.author.name })}</p>
                            </div>
                            <span className="status status-quiet">
                                <AppIcon name={coauthorIcons[post.state]} />
                                {t(`coauthors.${post.state}`)}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </PostsLayout>
    );
}
