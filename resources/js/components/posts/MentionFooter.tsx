import { router } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Button } from '../ui';
import { mentionsOf } from './mentions';
import type { PostBlock } from './types';

/**
 * Everybody a post mentions, under its text: with why a name is no link, for those who are
 * told, and with what the reader may do about their own mention.
 */
export function MentionFooter({ post, blocks }: { post: string; blocks: PostBlock[] }) {
    const t = useT();
    const action = useAction<string>();
    const [removing, setRemoving] = useState<string | null>(null);
    const mentions = mentionsOf(blocks);

    if (mentions.length === 0) return null;

    const address = (key: string) => `/posts/${post}/mentions/${key}/consent`;
    const answer = (name: string, key: string) =>
        router.post(address(key), {}, action.track(name, { preserveScroll: true }));
    const remove = (name: string, key: string) =>
        router.delete(address(key), action.track(name, { preserveScroll: true, onSuccess: () => setRemoving(null) }));

    return (
        <section className="mention-notes" aria-label={t('posts.mentions_in_post')}>
            <p className="label-icon">
                <AppIcon name="at" />
                {t('posts.mentions_in_post')}
            </p>
            <ul>
                {mentions.map(({ name, mark }) => {
                    const seen = mark.seen;
                    const href = seen?.href ?? (mark.user ? `/profiles/${mark.user}` : null);
                    const key = seen?.key;

                    return (
                        <li key={mark.user ?? key ?? href ?? name}>
                            {href ? (
                                <a
                                    href={href}
                                    className={seen?.me ? 'link mention-me' : 'link'}
                                    {...(mark.user ? { target: '_blank', rel: 'noopener' } : {})}
                                >
                                    {name}
                                </a>
                            ) : (
                                <span className={seen?.me ? 'mention-me' : undefined}>{name}</span>
                            )}
                            {seen?.me && <span className="muted">{t('posts.mention_you')}</span>}
                            {seen?.renamed && (
                                <span className="muted">{t('posts.mention_renamed', { name: seen.renamed })}</span>
                            )}
                            {seen?.reason && (
                                <span className="status status-quiet">
                                    <AppIcon name={seen.reason === 'pending' ? 'pending' : 'forbidden'} />
                                    {t(`posts.mention_${seen.reason}`)}
                                </span>
                            )}
                            {key && seen.me && seen.reason === 'pending' && (
                                <>
                                    <Button
                                        type="button"
                                        icon="check"
                                        busy={action.running === 'accept'}
                                        onClick={() => answer('accept', key)}
                                    >
                                        {t('posts.mention_accept')}
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="clear"
                                        busy={action.running === 'decline'}
                                        onClick={() => remove('decline', key)}
                                    >
                                        {t('posts.mention_decline')}
                                    </Button>
                                </>
                            )}
                            {key && seen.me && seen.href && (
                                <Button type="button" variant="secondary" icon="clear" onClick={() => setRemoving(key)}>
                                    {t('posts.mention_remove')}
                                </Button>
                            )}
                            {key && !seen.me && seen.reason === 'pending' && (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    busy={action.running === 'cancel'}
                                    onClick={() => remove('cancel', key)}
                                >
                                    {t('posts.mention_cancel')}
                                </Button>
                            )}
                        </li>
                    );
                })}
            </ul>
            <ConfirmDialog
                open={removing !== null}
                title={t('posts.mention_remove_title')}
                text={t('posts.mention_remove_text')}
                confirmLabel={t('posts.mention_remove')}
                icon="clear"
                busy={action.running === 'remove'}
                onConfirm={() => remove('remove', removing!)}
                onClose={() => setRemoving(null)}
            />
        </section>
    );
}
