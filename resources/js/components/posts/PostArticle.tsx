import { Link } from '@inertiajs/react';
import { useId, type ReactNode } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Avatar } from '../ui';
import { When } from '../When';
import { LinkCard } from './LinkCard';
import { MentionFooter } from './MentionFooter';
import { PostBody } from './PostBody';
import type { PostView } from './types';

/** A post as its readers see it. */
export function PostArticle({
    post,
    linked = true,
    level = 1,
    voting = true,
    children,
}: {
    post: PostView;
    linked?: boolean;
    /** Lower where the post is shown as part of another screen. */
    level?: 1 | 2 | 3;
    /** Whether its polls take votes here; in a list they are answered on the post's page. */
    voting?: boolean;
    /** What the list showing the post offers at its end. */
    children?: ReactNode;
}) {
    const t = useT();
    const id = useId();
    const Heading = `h${level}` as const;
    const name = <span className="font-semibold break-words">{post.author.name}</span>;

    return (
        <article className="card-body form-stack" aria-labelledby={id}>
            <header className="flex items-center gap-3">
                <Avatar user={post.author} />
                <div className="min-w-0">
                    <Heading id={id}>
                        {linked ? (
                            <Link href={`/u/${post.author.handle}`} className="link">
                                {name}
                            </Link>
                        ) : (
                            name
                        )}
                    </Heading>
                    {post.coauthors.length > 0 && (
                        <p className="muted break-words">
                            {t('coauthors.with')}{' '}
                            {post.coauthors.map((person, index) => (
                                <span key={person.id}>
                                    {index > 0 && ', '}
                                    <Link href={`/u/${person.handle}`} className="link">
                                        {person.name}
                                    </Link>
                                </span>
                            ))}
                        </p>
                    )}
                    {post.publishedAt && (
                        <p className="muted">
                            <When text="posts.published_on" at={post.publishedAt} time />
                        </p>
                    )}
                    {post.editedAt && (
                        <p className="muted label-icon">
                            <AppIcon name="edit" />
                            <When text="posts.edited_on" at={post.editedAt} time />
                        </p>
                    )}
                </div>
            </header>
            {post.linkCard?.position === 'above' && <LinkCard card={post.linkCard} />}
            <PostBody blocks={post.blocks} language={post.language} level={level} post={voting ? post.id : undefined} />
            {post.linkCard?.position === 'below' && <LinkCard card={post.linkCard} />}
            {post.editedAt && post.editNote && (
                <p className="muted break-words">{t('posts.edit_note_shown', { note: post.editNote })}</p>
            )}
            {voting && <MentionFooter post={post.id} blocks={post.blocks} />}
            {post.topics.length > 0 && (
                <ul className="chips" aria-label={t('posts.topics')}>
                    {post.topics.map((topic) => (
                        <li key={topic} className="status status-quiet">
                            {t(`interest.${topic}` as Key)}
                        </li>
                    ))}
                </ul>
            )}
            {children}
        </article>
    );
}
