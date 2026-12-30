import { Head } from '@inertiajs/react';
import { useRef } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Viewed } from '../../components/insights/Viewed';
import { PostArticle } from '../../components/posts/PostArticle';
import type { PostView } from '../../components/posts/types';
import { usePageFade } from '../../lib/fade';
import { useT } from '../../lib/i18n';

/** A public post alone, for another site's frame: nothing of the reader's own. */
export default function Embed({ post }: { post: PostView }) {
    const t = useT();
    const main = useRef<HTMLElement>(null);
    usePageFade(main);

    return (
        <main ref={main} className="embed">
            <Head title={t('posts.by', { name: post.author.name })} />
            <Viewed post={post.id} source="embed">
                <PostArticle post={post} linked={false} />
            </Viewed>
            <a href={`/posts/${post.id}`} target="_blank" rel="noopener noreferrer" className="link">
                <AppIcon name="forward" />
                {t('posts.open_original')}
            </a>
        </main>
    );
}
