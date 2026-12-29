import { useEffect, useState } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary, Reach } from '../../types';
import { AppIcon } from '../AppIcon';
import { Pending, Skeleton } from '../Loading';
import { ReachText } from '../Reach';
import { Select } from '../Select';
import { Avatar, Button } from '../ui';
import { PostArticle } from './PostArticle';
import type { Choice, PostView } from './types';

export interface Preview {
    reach: Reach;
    empty: boolean;
    people: PersonSummary[];
    hidden: number;
    total: number;
    previous: string | null;
    next: string | null;
    person: { person: PersonSummary; allowed: boolean; reason: string } | null;
    fingerprint: string;
}

export interface Guest {
    allowed: boolean;
    reason: string;
}

/** The post as one reader gets it, or the answer they get instead. */
function AsSeen({ label, post }: { label: string; post: PostView | null }) {
    const t = useT();

    return (
        <section className="form-stack" aria-label={label}>
            <p className="label">{label}</p>
            {post ? (
                <PostArticle post={post} linked={false} level={3} />
            ) : (
                <p className="card-body label-icon">
                    <AppIcon name="forbidden" />
                    {t('posts.not_available')}
                </p>
            )}
        </section>
    );
}

/** The answer for a choice: who is in, what one person gets and what a signed-out visitor gets. */
export function PreviewResult({
    preview,
    guest,
    friends,
    viewer,
    onViewer,
    onPage,
    guestPost,
    personPost,
}: {
    /** The post as a signed-out visitor and the checked person would be shown it. */
    guestPost: PostView | null;
    personPost: PostView | null;
    preview: Preview;
    guest: Guest;
    friends: PersonSummary[];
    viewer: number | null;
    onViewer: (viewer: number | null) => void;
    onPage: (url: string) => void;
}) {
    const t = useT();

    return (
        <div className="form-stack">
            <ReachText reach={preview.reach} />
            {preview.empty && (
                <p role="alert" className="label-icon text-warn">
                    <AppIcon name="error" />
                    {t('posts.nobody_reads')}
                </p>
            )}
            <p className="label-icon">
                <AppIcon name={guest.allowed ? 'done' : 'forbidden'} />
                {t(guest.allowed ? 'posts.guest_sees' : 'posts.guest_sees_not')}
            </p>
            {!guest.allowed && <p className="muted">{t(`privacy_reason.${guest.reason}` as Key)}</p>}
            <AsSeen label={t('posts.as_guest')} post={guest.allowed ? guestPost : null} />

            {friends.length > 0 && (
                <Select
                    label={t('posts.check_person')}
                    icon="user"
                    value={viewer === null ? '' : String(viewer)}
                    options={[
                        { value: '', label: t('posts.check_nobody'), icon: 'clear' },
                        ...friends.map((friend) => ({
                            value: String(friend.id),
                            label: `${friend.name} (@${friend.handle})`,
                            icon: 'user' as const,
                        })),
                    ]}
                    onChange={(value) => onViewer(value === '' ? null : Number(value))}
                />
            )}
            {preview.person && (
                <div role="status">
                    <p className="label-icon font-semibold">
                        <AppIcon name={preview.person.allowed ? 'done' : 'forbidden'} />
                        {t(preview.person.allowed ? 'posts.person_reads' : 'posts.person_reads_not', {
                            name: preview.person.person.name,
                        })}
                    </p>
                    <p className="muted">{t(`privacy_reason.${preview.person.reason}` as Key)}</p>
                    <AsSeen
                        label={t('posts.as_person', { name: preview.person.person.name })}
                        post={preview.person.allowed ? personPost : null}
                    />
                </div>
            )}

            {preview.total > 0 && (
                <div>
                    <p className="label">{t('posts.readers', { count: preview.total })}</p>
                    <ul className="rows">
                        {preview.people.map((person) => (
                            <li key={person.id} className="row">
                                <Avatar user={person} className="avatar-small" />
                                <span className="min-w-0 flex-1 break-words">
                                    {person.name} <span className="muted">@{person.handle}</span>
                                </span>
                            </li>
                        ))}
                    </ul>
                    {preview.hidden > 0 && (
                        <p className="muted">{t('posts.readers_hidden', { count: preview.hidden })}</p>
                    )}
                    <div className="flex justify-between gap-2">
                        {preview.previous ? (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="back"
                                onClick={() => onPage(preview.previous!)}
                            >
                                {t('pagination.previous')}
                            </Button>
                        ) : (
                            <span />
                        )}
                        {preview.next && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="forward"
                                onClick={() => onPage(preview.next!)}
                            >
                                {t('pagination.next')}
                            </Button>
                        )}
                    </div>
                </div>
            )}
        </div>
    );
}

export function previewQuery(
    choice: Choice,
    media: number[],
    viewer: number | null,
    { post, keepMembers }: { post?: string; keepMembers?: boolean } = {},
) {
    const query = new URLSearchParams({ audience: choice.audience, comment: choice.comment });
    if (post) query.set('post', post);
    if (keepMembers) query.set('keep_members', '1');
    for (const [name, values] of [
        ['include_people', choice.includePeople],
        ['exclude_people', choice.excludePeople],
        ['include_circles', choice.includeCircles],
        ['exclude_circles', choice.excludeCircles],
        ['media', media],
    ] as const) {
        for (const value of values) query.append(`${name}[]`, String(value));
    }
    if (viewer !== null) query.set('viewer', String(viewer));

    return query.toString();
}

/** The preview of a choice not yet saved, asked of the server while it is being made. */
export function LivePreview({
    choice,
    media,
    friends,
    onFingerprint,
    post,
    keepMembers,
    shownPost,
}: {
    choice: Choice;
    media: number[];
    friends: PersonSummary[];
    onFingerprint: (fingerprint: string) => void;
    post?: string;
    keepMembers: boolean;
    /** The post as it stands in the form, shown to whoever may read it. */
    shownPost: PostView;
}) {
    const t = useT();
    const [viewer, setViewer] = useState<number | null>(null);
    const [page, setPage] = useState('1');
    const [attempt, setAttempt] = useState(0);
    const query = previewQuery(choice, media, viewer, { post, keepMembers });
    const address = `/posts/audience/preview?${query}&page=${page}`;
    const [answer, setAnswer] = useState<{ asked: string; preview: Preview; guest: Guest } | 'failed' | null>(null);

    useEffect(() => {
        const abort = new AbortController();
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        fetch(address, { headers: { Accept: 'application/json' }, signal: abort.signal })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then((body: { preview: Preview; guest: Guest }) => {
                setAnswer({ asked: address, ...body });
                onFingerprint(body.preview.fingerprint);
            })
            .catch(() => {
                if (!abort.signal.aborted) setAnswer('failed');
            });

        return () => abort.abort();
        // The callback only stores what arrived; a new one does not ask again.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [address, attempt]);

    const failed = answer === 'failed';
    const shown = answer !== null && answer !== 'failed' && answer.asked === address ? answer : null;
    const waiting = useLatched(!failed && shown === null);

    if (waiting) return <Skeleton shape="list" />;

    return (
        <Pending
            busy={false}
            label={t('posts.preview_loading')}
            error={failed ? t('posts.preview_failed') : undefined}
            onRetry={() => setAttempt((tries) => tries + 1)}
        >
            {shown && (
                <PreviewResult
                    guestPost={shownPost}
                    personPost={shownPost}
                    preview={shown.preview}
                    guest={shown.guest}
                    friends={friends}
                    viewer={viewer}
                    onViewer={(next) => {
                        setViewer(next);
                        setPage('1');
                    }}
                    onPage={(url) => setPage(new URL(url, window.location.origin).searchParams.get('page') ?? '1')}
                />
            )}
        </Pending>
    );
}
