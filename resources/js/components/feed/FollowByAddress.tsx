import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Form } from '../Form';
import { Skeleton } from '../Loading';
import { Button, ErrorText, Field } from '../ui';
import { Card } from './FeedCard';
import { toast } from '../../lib/toast';
import type { SourcePreview } from './sources';

/** Looking a source up leaves the rest of the screen as it is. */
const LOOK = { only: ['preview'], preserveState: true, preserveScroll: true };

export function lookAt(data: Record<string, string>, options = {}) {
    router.get('/feed/sources', data, { ...LOOK, ...options });
}

/** The page of a starter set of this site, which previews and follows its authors itself. */
function setPage(address: string): string | null {
    try {
        const url = new URL(address.trim(), window.location.origin);
        const set = url.origin === window.location.origin && /^\/starter-sets\/\d+$/.test(url.pathname);

        return set ? url.pathname : null;
    } catch {
        return null;
    }
}

/** Adds a source by the address of its page here, with a look at its posts first. */
export function FollowByAddress({ preview, follows }: { preview: SourcePreview | null; follows: boolean }) {
    const t = useT();
    const action = useAction<'find' | 'follow'>();
    const { errors } = usePage().props;
    const [address, setAddress] = useState('');
    const name = preview?.kind === 'topic' ? t(`interest.${preview.key}` as Key) : (preview?.name ?? '');

    const follow = (seen: SourcePreview) => {
        const data = { kind: seen.kind!, key: seen.key, via: 'address' };
        const options = action.track('follow', {
            preserveScroll: true,
            preserveState: true,
            onError: () => toast('follow.failed', 'error'),
        });
        // A topic is followed at once; an author may have to agree first, so that answer is waited for.
        if (seen.kind !== 'topic') return router.post('/feed/sources', data, options);
        router
            .optimistic<{ preview: SourcePreview }>((props) => ({ preview: { ...props.preview, following: true } }))
            .post('/feed/sources', data, options);
    };

    return (
        <section id="add-source" className="card-body form-stack">
            <Form
                title={t('feed.add_by_address')}
                method="get"
                action="/feed/sources"
                icon="link"
                intro={<p className="muted">{t('feed.address_hint')}</p>}
                onSubmit={() => {
                    const set = setPage(address);
                    if (set) router.visit(set);
                    else lookAt({ address }, action.track('find'));
                }}
            >
                <Field
                    label={t('feed.address')}
                    name="address"
                    icon="link"
                    inputMode="url"
                    value={address}
                    onChange={(event) => setAddress(event.target.value)}
                />
                <Button icon="search" busy={action.running === 'find'}>
                    {t('feed.find_source')}
                </Button>
            </Form>
            {action.running === 'find' && <Skeleton shape="post" />}
            {action.running !== 'find' && preview && preview.kind === null && (
                <p role="status" className="muted label-icon">
                    <AppIcon name="forbidden" />
                    {t('feed.source_not_found')}
                </p>
            )}
            {action.running !== 'find' && preview && preview.kind !== null && (
                <section className="form-stack" aria-labelledby="preview">
                    <h3 id="preview" className="title-card label-icon">
                        <AppIcon name={preview.kind === 'topic' ? 'list' : 'user'} />
                        {t('feed.preview_of', { name })}
                    </h3>
                    {preview.following || preview.requested ? (
                        <p className={preview.following ? 'status status-ok' : 'status status-quiet'}>
                            <AppIcon name={preview.following ? 'done' : 'pending'} />
                            {t(preview.following ? 'feed.following_already' : 'feed.follow_requested')}
                        </p>
                    ) : (
                        (preview.kind === 'topic' || follows) && (
                            <Button
                                type="button"
                                icon="rss"
                                busy={action.running === 'follow'}
                                aria-label={t('follow.follow_label', { name })}
                                onClick={() => follow(preview)}
                            >
                                {t('follow.follow')}
                            </Button>
                        )
                    )}
                    <ErrorText>{errors.key}</ErrorText>
                    {preview.posts.length === 0 ? (
                        <p className="muted">{t('feed.preview_empty')}</p>
                    ) : (
                        preview.posts.map((post) => <Card key={post.id} post={post} />)
                    )}
                </section>
            )}
        </section>
    );
}
