import { Link } from '@inertiajs/react';
import { useId } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Avatar } from '../ui';
import { When } from '../When';
import type { PostView } from './types';

/** A post as its readers see it. */
export function PostArticle({
    post,
    linked = true,
    level = 1,
}: {
    post: PostView;
    linked?: boolean;
    /** Lower where the post is shown as an example inside another screen. */
    level?: 1 | 3;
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
            <div className="post-body" lang={post.language}>
                {post.blocks.map((block) =>
                    block.type === 'paragraph' ? (
                        <p key={block.key} className="post-text">
                            {block.text}
                        </p>
                    ) : (
                        <figure key={block.key}>
                            <img
                                src={block.url}
                                alt={block.alt}
                                width={block.width}
                                height={block.height}
                                loading="lazy"
                                className="post-picture"
                            />
                            {block.caption && <figcaption className="muted">{block.caption}</figcaption>}
                        </figure>
                    ),
                )}
            </div>
            {post.editedAt && post.editNote && (
                <p className="muted break-words">{t('posts.edit_note_shown', { note: post.editNote })}</p>
            )}
            {post.topics.length > 0 && (
                <ul className="chips" aria-label={t('posts.topics')}>
                    {post.topics.map((topic) => (
                        <li key={topic} className="status status-quiet">
                            {t(`interest.${topic}` as Key)}
                        </li>
                    ))}
                </ul>
            )}
        </article>
    );
}
