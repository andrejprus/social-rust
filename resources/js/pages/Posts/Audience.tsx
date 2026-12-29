import { Link, router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { CopyLink } from '../../components/CopyLink';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { AudienceDetails } from '../../components/posts/AudienceDetails';
import { PreviewResult, type Guest, type Preview } from '../../components/posts/AudiencePreview';
import { choiceInput, type Choice, type PostAudience, type PostView } from '../../components/posts/types';
import { Select } from '../../components/Select';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

export interface ShareLink {
    id: number;
    expiresAt: string;
    live: boolean;
    revoked: boolean;
    createdAt: string;
}

export interface Change {
    id: number;
    from: PostAudience | null;
    to: PostAudience | null;
    at: string;
}

export default function Audience({
    post,
    version,
    published,
    choice: stored,
    preview,
    viewer,
    guest,
    links,
    lifetimes,
    token,
    changes,
    circles,
    friends,
    named,
    guestPost,
    viewerPost,
}: {
    named: PersonSummary[];
    guestPost: PostView | null;
    viewerPost: PostView | null;
    post: PostView;
    version: number;
    published: boolean;
    choice: Choice;
    preview: Preview;
    viewer: number | null;
    guest: Guest;
    links: ShareLink[];
    lifetimes: number[];
    token: string | null;
    changes: Change[];
    circles: CircleSummary[];
    friends: PersonSummary[];
}) {
    const t = useT();
    const id = useId();
    const errors = usePage().props.errors;
    const action = useAction<string>();
    const looking = useLatched(action.running === 'look');
    const [choice, setChoice] = useState(stored);
    const [keepMembers, setKeepMembers] = useState(false);
    const [widening, setWidening] = useState<string | null>(null);
    const [days, setDays] = useState(String(lifetimes[1] ?? lifetimes[0]));
    const people = [...friends, ...named.filter((person) => !friends.some((friend) => friend.id === person.id))];
    const audienceName = (audience: PostAudience | null) =>
        audience ? t(`post_audience.${audience}`) : t('filter.unknown');
    const look = (url: string, data: Record<string, string | number> = {}) =>
        router.get(url, data, action.track('look', { preserveScroll: true, preserveState: true }));
    const save = (confirmed: boolean) =>
        router.put(
            `/posts/${post.id}/audience`,
            { choice: choiceInput(choice, keepMembers), version, confirm_widening: confirmed },
            action.track('save', {
                preserveScroll: true,
                preserveState: true,
                onSuccess: (page) => {
                    // As stored: kept members are now people, not circles.
                    setChoice(page.props.choice as Choice);
                    setWidening(null);
                    setKeepMembers(false);
                },
                onError: (failed) => setWidening(failed.confirm_widening ?? null),
            }),
        );

    return (
        <>
            <h1 className="title-page">{t('posts.audience')}</h1>
            <Link
                href={published ? `/posts/${post.id}` : `/posts/${post.id}/edit`}
                className={buttonClass('secondary')}
            >
                <AppIcon name="back" />
                {t('posts.back_to_post')}
            </Link>

            <section className="card-body form-stack">
                <AudienceDetails
                    choice={choice}
                    onChange={setChoice}
                    keepMembers={keepMembers}
                    onKeepMembers={setKeepMembers}
                    circles={circles}
                    friends={people}
                    post={post.id}
                    shownPost={post}
                    media={post.blocks.flatMap((block) => (block.type === 'image' ? [block.media] : []))}
                    onFingerprint={() => {}}
                    onDone={() => save(false)}
                    submitLabel={t('posts.save_audience')}
                    busy={action.running === 'save'}
                />
                <ErrorText>{errors.choice}</ErrorText>
                <ErrorText>{errors.version}</ErrorText>
            </section>

            <section className="card-body form-stack" aria-labelledby={`${id}-now`}>
                <h2 id={`${id}-now`} className="title-card label-icon">
                    <AppIcon name="reveal" />
                    {t('posts.now_title')}
                </h2>
                {looking ? (
                    <Skeleton shape="list" />
                ) : (
                    <PreviewResult
                        guestPost={guestPost}
                        personPost={viewerPost}
                        preview={preview}
                        guest={guest}
                        friends={friends}
                        viewer={viewer}
                        onViewer={(next) => look(`/posts/${post.id}/audience`, next === null ? {} : { viewer: next })}
                        onPage={(url) => look(url.replace(/^[a-z]+:\/\/[^/]+/i, ''))}
                    />
                )}
            </section>

            {published && (
                <FormCard
                    title={t('posts.link_title')}
                    icon="key"
                    intro={<p className="muted">{t('posts.link_text')}</p>}
                    onSubmit={() =>
                        router.post(
                            `/posts/${post.id}/share-links`,
                            { days: Number(days) },
                            action.track('link', { preserveScroll: true, preserveState: true }),
                        )
                    }
                    after={
                        <>
                            {token && (
                                <div role="status">
                                    <p>{t('posts.link_once')}</p>
                                    <p className="wrap-anywhere">{`/posts/shared/${token}`}</p>
                                    <CopyLink path={`/posts/shared/${token}`} />
                                </div>
                            )}
                            {links.length > 0 && (
                                <ul className="rows">
                                    {links.map((link) => (
                                        <li key={link.id} className="row">
                                            <AppIcon name={link.live ? 'key' : 'forbidden'} />
                                            <div className="min-w-0 flex-1">
                                                <p>
                                                    <When
                                                        text={link.live ? 'posts.link_until' : 'posts.link_ended_at'}
                                                        at={link.expiresAt}
                                                        time
                                                    />
                                                </p>
                                                {link.revoked && <p className="muted">{t('posts.link_revoked')}</p>}
                                            </div>
                                            {link.live && (
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon="delete"
                                                    busy={action.running === `revoke-${link.id}`}
                                                    onClick={() =>
                                                        router.delete(
                                                            `/posts/${post.id}/share-links/${link.id}`,
                                                            action.track(`revoke-${link.id}`, {
                                                                preserveScroll: true,
                                                                preserveState: true,
                                                            }),
                                                        )
                                                    }
                                                >
                                                    {t('posts.link_end')}
                                                </Button>
                                            )}
                                        </li>
                                    ))}
                                </ul>
                            )}
                        </>
                    }
                >
                    <Select
                        label={t('posts.link_lifetime')}
                        icon="joined"
                        value={days}
                        error={errors.days}
                        options={lifetimes.map((value) => ({
                            value: String(value),
                            label: t('posts.days', { count: value }),
                            icon: 'calendar',
                        }))}
                        onChange={setDays}
                    />
                    <Button icon="create" busy={action.running === 'link'}>
                        {t('posts.link_make')}
                    </Button>
                </FormCard>
            )}

            <section className="card-body form-stack" aria-labelledby={`${id}-history`}>
                <h2 id={`${id}-history`} className="title-card label-icon">
                    <AppIcon name="history" />
                    {t('posts.history_title')}
                </h2>
                {changes.length === 0 ? (
                    <p className="muted">{t('posts.history_empty')}</p>
                ) : (
                    <ul className="rows">
                        {changes.map((change) => (
                            <li key={change.id} className="row">
                                <AppIcon name="history" />
                                <div className="min-w-0 flex-1">
                                    <p>
                                        {t('posts.history_change', {
                                            from: audienceName(change.from),
                                            to: audienceName(change.to),
                                        })}
                                    </p>
                                    <p className="muted">
                                        <When text="posts.saved_on" at={change.at} time />
                                    </p>
                                </div>
                            </li>
                        ))}
                    </ul>
                )}
            </section>

            <ConfirmDialog
                open={widening !== null}
                title={t('posts.widen_title')}
                text={widening ?? ''}
                confirmLabel={t('posts.widen_confirm')}
                icon="check"
                variant="primary"
                busy={action.running === 'save'}
                onConfirm={() => save(true)}
                onClose={() => setWidening(null)}
            />
        </>
    );
}

Audience.layout = inApp((_, t) => ({ title: t('posts.audience') }));
