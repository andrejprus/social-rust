import { Link } from '@inertiajs/react';
import { useEffect, useRef, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { halfSeen } from '../../lib/seen';
import { AppIcon } from '../AppIcon';
import { Menu, type MenuItem } from '../Menu';
import { ReactionBar } from '../reactions/ReactionBar';
import { Avatar, Button } from '../ui';
import { When } from '../When';
import { anchorOf, type ReplyView } from './types';

/** How long a new reply stands on the screen before it counts as read. */
const SEEN_AFTER = 1000;

/** Reports an unread reply once it has been in front of the reader. */
function useSeenReply(id: number, unread: boolean, onSeen: (id: number) => void) {
    const element = useRef<HTMLElement>(null);

    useEffect(() => {
        if (!unread || !element.current || typeof IntersectionObserver === 'undefined') return;

        let timer: ReturnType<typeof setTimeout> | undefined;
        const observer = new IntersectionObserver(
            ([entry]) => {
                if (!entry || !halfSeen(entry) || document.hidden) {
                    clearTimeout(timer);
                    timer = undefined;

                    return;
                }
                timer ??= setTimeout(() => {
                    onSeen(id);
                    observer.disconnect();
                }, SEEN_AFTER);
            },
            // Steps fine enough to notice when a reply taller than the screen fills half of it.
            { threshold: Array.from({ length: 21 }, (_, step) => step / 20) },
        );
        observer.observe(element.current);

        return () => {
            clearTimeout(timer);
            observer.disconnect();
        };
    }, [id, unread, onSeen]);

    return element;
}

export function Reply({
    reply,
    unread,
    items,
    canReply,
    onReply,
    onSeen,
    onSource,
    children,
}: {
    reply: ReplyView;
    /** As the thread sees it: marking a branch read takes the mark off. */
    unread: ReplyView['unread'];
    /** What else can be done with it. */
    items: MenuItem[];
    canReply: boolean;
    onReply: () => void;
    onSeen: (id: number) => void;
    /** Takes the reader to the words that were quoted. */
    onSource: () => void;
    /** The text, or the form that changes it. */
    children?: ReactNode;
}) {
    const t = useT();
    const seen = useSeenReply(reply.id, unread !== null, onSeen);
    const name = reply.anonymous ? t('comments.anonymous_name') : (reply.author?.name ?? '');
    const heading = `${anchorOf(reply.id)}-name`;

    if (reply.gone) {
        return (
            <article
                id={anchorOf(reply.id)}
                tabIndex={-1}
                className="reply reply-gone muted"
                aria-label={t('comments.gone')}
            >
                <span className="label-icon">
                    <AppIcon name="hide" />
                    {t('comments.gone')}
                </span>
            </article>
        );
    }

    return (
        <article id={anchorOf(reply.id)} ref={seen} tabIndex={-1} className="reply" aria-labelledby={heading}>
            <header className="reply-head">
                <Avatar user={reply.author ?? { name: '', avatarUrl: null }} className="reply-avatar" />
                <h3 id={heading} className="font-semibold break-words">
                    {reply.author?.handle ? (
                        <Link href={`/u/${reply.author.handle}`} className="link">
                            {name}
                        </Link>
                    ) : (
                        name
                    )}
                </h3>
                {reply.own && <span className="status status-quiet">{t('comments.you')}</span>}
                {reply.byPostAuthor && <span className="status status-quiet">{t('comments.by_author')}</span>}
                {reply.private && (
                    <span className="status status-quiet label-icon">
                        <AppIcon name="lock" />
                        {t('comments.private_mark')}
                    </span>
                )}
                {unread && (
                    <span className="status unread-mark">
                        <span aria-hidden="true" className="unread-dot" />
                        {t(unread === 'new' ? 'comments.new' : 'comments.changed')}
                    </span>
                )}
                {reply.createdAt && (
                    <span className="muted">
                        <When text="comments.written_on" at={reply.createdAt} time />
                    </span>
                )}
            </header>
            {reply.replyingTo && (
                <p className="muted">
                    {reply.replyingTo.anonymous
                        ? t('comments.replying_to_anonymous')
                        : reply.replyingTo.name
                          ? t('comments.replying_to', { name: reply.replyingTo.name })
                          : t('comments.replying_to_gone')}
                </p>
            )}
            {reply.to.length > 0 && (
                <p className="muted break-words">
                    {t('comments.to')}{' '}
                    {reply.to.map((handle, index) => (
                        <span key={handle}>
                            {index > 0 && ', '}
                            <Link href={`/u/${handle}`} className="link">
                                @{handle}
                            </Link>
                        </span>
                    ))}
                </p>
            )}
            {reply.quote && (
                <figure className="reply-quote">
                    <figcaption className="muted">
                        {t(reply.quote.source ? 'comments.quote_of_reply' : 'comments.quote_of_post')}
                    </figcaption>
                    {reply.quote.text && (
                        <blockquote className="whitespace-pre-wrap break-words">{reply.quote.text}</blockquote>
                    )}
                    {reply.quote.changed && <p className="muted">{t('comments.quote_changed')}</p>}
                    {reply.quote.available ? (
                        <Button type="button" variant="link" icon="move-up" onClick={onSource}>
                            {t('comments.quote_original')}
                        </Button>
                    ) : (
                        <p className="muted">{t('comments.quote_unavailable')}</p>
                    )}
                </figure>
            )}
            {children}
            {reply.image && (
                <img
                    src={reply.image.url}
                    width={reply.image.width}
                    height={reply.image.height}
                    alt={reply.image.alt}
                    loading="lazy"
                    className="reply-picture"
                />
            )}
            {reply.editedAt && (
                <p className="muted label-icon">
                    <AppIcon name="edit" />
                    <When text="comments.edited_on" at={reply.editedAt} time />
                </p>
            )}
            {reply.note && <p className="muted break-words">{t('comments.note', { note: reply.note })}</p>}
            {reply.reactions && <ReactionBar target="comment" id={reply.id} summary={reply.reactions} />}
            <div className="reply-actions">
                {canReply && (
                    <Button type="button" variant="link" icon="reply" onClick={onReply}>
                        {t('comments.reply')}
                    </Button>
                )}
                <Menu label={t('comments.actions', { name })} icon="more" triggerClass="control-button" items={items} />
            </div>
        </article>
    );
}
