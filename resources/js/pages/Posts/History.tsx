import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import type { PostBlock } from '../../components/posts/types';
import { buttonClass, EmptyState } from '../../components/ui';
import { When } from '../../components/When';
import AppLayout from '../../layouts/AppLayout';
import GuestLayout from '../../layouts/GuestLayout';
import { useT, type Key } from '../../lib/i18n';

interface Version {
    number: number;
    blocks: PostBlock[];
    editKind: 'minor' | 'major' | null;
    note: string | null;
    at: string;
    current: boolean;
}

export default function History({
    post,
    own,
    public: open,
    versions,
}: {
    post: string;
    own: boolean;
    public: boolean;
    versions: Version[];
}) {
    const t = useT();
    const { user } = usePage().props;
    const content = (
        <>
            <h1 className="title-page">{t('posts.history')}</h1>
            <Link href={`/posts/${post}`} className={buttonClass('secondary')}>
                <AppIcon name="back" />
                {t('posts.back_to_post')}
            </Link>
            {own && <p className="muted">{t(open ? 'posts.history_is_public' : 'posts.history_is_private')}</p>}
            {versions.length === 0 ? (
                <EmptyState icon="history" title={t('posts.no_history_title')} text={t('posts.no_history_text')} />
            ) : (
                <ol className="form-stack">
                    {versions.map((version) => (
                        <li key={version.number} className="card-body form-stack">
                            <h2 className="font-semibold">
                                <When text="posts.version_of" at={version.at} time />
                            </h2>
                            <ul className="chips">
                                {version.current && (
                                    <li className="status status-ok">
                                        <AppIcon name="done" />
                                        {t('posts.version_current')}
                                    </li>
                                )}
                                {version.editKind && (
                                    <li className="status status-quiet">
                                        <AppIcon name="edit" />
                                        {t(`posts.edit_kind_${version.editKind}` as Key)}
                                    </li>
                                )}
                            </ul>
                            {version.note && (
                                <p className="muted break-words">
                                    {t('posts.edit_note_shown', { note: version.note })}
                                </p>
                            )}
                            <div className="post-body">
                                {version.blocks.map((block) =>
                                    block.type === 'paragraph' ? (
                                        <p key={block.key} className="post-text">
                                            {block.text}
                                        </p>
                                    ) : (
                                        <img
                                            key={block.key}
                                            src={block.url}
                                            alt={block.alt}
                                            width={block.width}
                                            height={block.height}
                                            loading="lazy"
                                            className="post-picture"
                                        />
                                    ),
                                )}
                            </div>
                        </li>
                    ))}
                </ol>
            )}
        </>
    );

    return user ? (
        <AppLayout title={t('posts.history')}>{content}</AppLayout>
    ) : (
        <GuestLayout title={t('posts.history')} variant="document">
            {content}
        </GuestLayout>
    );
}
