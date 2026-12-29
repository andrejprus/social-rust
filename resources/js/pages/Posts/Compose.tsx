import { Link, router, usePage } from '@inertiajs/react';
import { useEffect, useId, useRef, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { ConfirmDialog, Dialog } from '../../components/Dialog';
import { FilePicker } from '../../components/FilePicker';
import { Form } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { AudienceChoice, AudienceDetails } from '../../components/posts/AudienceDetails';
import { PostText } from '../../components/posts/PostText';
import { paragraphs, postLength } from '../../components/posts/text';
import { choiceInput, type Choice, type PictureBlock, type PostBlock } from '../../components/posts/types';
import { Select } from '../../components/Select';
import { Avatar, Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { When } from '../../components/When';
import AppLayout from '../../layouts/AppLayout';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { CircleSummary, PersonSummary } from '../../types';

export interface Draft {
    id: string;
    version: number;
    clientId: string;
    blocks: PostBlock[];
    pictures: PictureBlock[];
    choice: Choice;
    language: string;
    topics: string[];
}

export interface ComposeProps {
    draft: Draft | null;
    resume?: { id: string; excerpt: string; updatedAt: string } | null;
    identities: { key: string; name: string; avatarUrl: string | null }[];
    /** The permitted author the opening address asked for. */
    identity?: string | null;
    defaults: Choice;
    circles: CircleSummary[];
    friends: PersonSummary[];
    /** Everybody the defaults or the draft already name. */
    named?: PersonSummary[];
    topics: string[];
    languages: string[];
    maxChars: number;
    maxImages: number;
    from: string | null;
    prefill: string;
    clientId: string;
}

const textOf = (draft: Draft) =>
    draft.blocks.flatMap((block) => (block.type === 'paragraph' ? [block.text] : [])).join('\n\n');

/** The pictures the draft names, then those uploaded and not yet named by a saved block. */
function picturesOf(draft: Draft): PictureBlock[] {
    const named = draft.blocks.filter((block): block is PictureBlock => block.type === 'image');

    return [...named, ...draft.pictures.filter((it) => !named.some((block) => block.media === it.media))];
}

export function blocksOf(text: string, pictures: PictureBlock[]) {
    return [
        ...paragraphs(text).map((part, index) => ({ kind: 'paragraph', key: `p${index + 1}`, text: part })),
        ...pictures.map((picture) => ({
            kind: 'image',
            key: picture.key,
            media: picture.media,
            alt: picture.alt,
            caption: picture.caption || null,
        })),
    ];
}

type Question =
    | { kind: 'widen'; text: string }
    | { kind: 'clear' }
    | { kind: 'delete' }
    | { kind: 'leave'; to: string };

export default function Compose({
    draft,
    resume,
    identities,
    identity: asked,
    defaults,
    circles,
    friends,
    named = [],
    topics,
    languages,
    maxChars,
    maxImages,
    from,
    prefill,
    clientId,
}: ComposeProps) {
    const t = useT();
    const id = useId();
    const errors = usePage().props.errors;
    const action = useAction<'publish' | 'save' | 'picture' | 'delete'>();
    const textarea = useRef<HTMLTextAreaElement>(null);
    const [composer] = useState(() => draft?.clientId ?? clientId);
    const [text, setText] = useState(() => (draft ? textOf(draft) : prefill));
    const [pictures, setPictures] = useState<PictureBlock[]>(() => (draft ? picturesOf(draft) : []));
    const [choice, setChoice] = useState<Choice>(() => draft?.choice ?? defaults);
    const [keepMembers, setKeepMembers] = useState(false);
    const [language, setLanguage] = useState(draft?.language ?? 'en');
    const [chosen, setChosen] = useState<string[]>(draft?.topics ?? []);
    const [identity, setIdentity] = useState(asked ?? identities[0]?.key ?? 'person');
    const [details, setDetails] = useState(false);
    const [full, setFull] = useState(false);
    const [file, setFile] = useState<File | null>(null);
    const [sending, setSending] = useState(0);
    const [question, setQuestion] = useState<Question | null>(null);
    const [resuming, setResuming] = useState(true);
    // The readers and pictures the author last looked at; a change makes it stale.
    const [fingerprint, setFingerprint] = useState<string | null>(null);

    const snapshot = JSON.stringify([text, pictures, choice, language, chosen]);
    const [saved, setSaved] = useState(() =>
        JSON.stringify([
            draft ? textOf(draft) : '',
            draft ? picturesOf(draft) : [],
            draft?.choice ?? defaults,
            draft?.language ?? 'en',
            draft?.topics ?? [],
        ]),
    );
    const dirty = snapshot !== saved;
    const unsaved = useRef(dirty);
    unsaved.current = dirty;
    const leaving = useRef(false);

    // Pictures that arrived with an upload join those on screen; removed ones do not return.
    const seen = useRef(new Set(pictures.map((picture) => picture.media)));
    useEffect(() => {
        const fresh = (draft?.pictures ?? []).filter((picture) => !seen.current.has(picture.media));
        if (fresh.length === 0) return;
        for (const picture of fresh) seen.current.add(picture.media);
        setPictures((current) => [...current, ...fresh]);
        setFingerprint(null);
    }, [draft?.pictures]);

    useEffect(() => {
        const warn = (event: BeforeUnloadEvent) => {
            if (unsaved.current && !leaving.current) event.preventDefault();
        };
        window.addEventListener('beforeunload', warn);
        const stop = router.on('before', (event) => {
            const { method, url, prefetch } = event.detail.visit;
            const away = url.pathname !== window.location.pathname;
            if (method !== 'get' || prefetch || !away || !unsaved.current || leaving.current) return;
            setQuestion({ kind: 'leave', to: url.href });

            return false;
        });

        return () => {
            window.removeEventListener('beforeunload', warn);
            stop();
        };
    }, []);

    const length = postLength(text);
    const over = length - maxChars;
    const reason =
        over > 0
            ? t('posts.reason_long', { count: over })
            : length === 0 && pictures.length === 0
              ? t('posts.reason_empty')
              : null;
    const back = from ?? '/feed';
    // A named person who is not a friend still has to be visible to be removed.
    const people = [...friends, ...named.filter((person) => !friends.some((friend) => friend.id === person.id))];
    const author = identities.find((it) => it.key === identity) ?? identities[0];
    const shownPost = {
        id: draft?.id ?? '',
        author: { id: 0, name: author.name, handle: '', avatarUrl: author.avatarUrl },
        blocks: [
            ...paragraphs(text).map((part, index) => ({
                type: 'paragraph' as const,
                key: `p${index + 1}`,
                text: part,
            })),
            ...pictures,
        ],
        language,
        topics: chosen,
        stage: 'draft' as const,
        publishedAt: null,
    };

    const change = (next: Choice) => {
        setChoice(next);
        setFingerprint(null);
    };

    const send = (
        name: 'publish' | 'save',
        extra: { confirm_widening?: boolean; checkpoint?: boolean; blocks?: ReturnType<typeof blocksOf> } = {},
        done?: () => void,
        sent = snapshot,
    ) => {
        const publish = name === 'publish';
        const data = {
            client_id: composer,
            version: draft?.version,
            blocks: extra.blocks ?? blocksOf(text, pictures),
            choice: choiceInput(choice, keepMembers),
            language,
            topics: chosen,
            publish,
            as: identity,
            from,
            fingerprint: publish ? fingerprint : null,
            confirm_widening: extra.confirm_widening ?? false,
            checkpoint: extra.checkpoint ?? false,
        };
        const options = action.track(name, {
            preserveState: true,
            preserveScroll: true,
            onSuccess: () => {
                setSaved(sent);
                unsaved.current = false;
                setQuestion(null);
                done?.();
            },
            onError: (failed) => {
                setQuestion(failed.confirm_widening ? { kind: 'widen', text: failed.confirm_widening } : null);
                // What was looked at is no longer what would be published.
                if (failed.fingerprint) setFingerprint(null);
            },
        });
        if (draft) router.patch(`/posts/${draft.id}`, data, options);
        else router.post('/posts', data, options);
    };

    const publish = (confirmed = false) => {
        if (reason) return textarea.current?.focus();
        send('publish', { confirm_widening: confirmed });
    };

    const upload = (picture: File | null) => {
        setFile(picture);
        if (!picture) return;
        setSending(0);
        router.post(
            '/posts/media',
            {
                client_id: composer,
                post: draft?.id,
                key: `img-${Date.now().toString(36)}`,
                image: picture,
                from,
            },
            action.track('picture', {
                forceFormData: true,
                preserveState: true,
                preserveScroll: true,
                onSuccess: () => setFile(null),
                onProgress: (progress) => setSending(progress?.percentage ?? 0),
            }),
        );
    };

    const clear = () => {
        const reset = () => {
            setText('');
            setPictures([]);
            setFingerprint(null);
            setQuestion(null);
            textarea.current?.focus();
        };
        // A draft keeps what was there as a checkpoint.
        const cleared = JSON.stringify(['', [], choice, language, chosen]);
        if (draft) send('save', { checkpoint: true, blocks: [] }, reset, cleared);
        else reset();
    };

    const leave = (to: string) => {
        leaving.current = true;
        router.visit(to);
    };

    const describe = (index: number, changes: Partial<PictureBlock>) =>
        setPictures(pictures.map((picture, at) => (at === index ? { ...picture, ...changes } : picture)));

    return (
        <AppLayout title={t('posts.compose_title')}>
            {resume && resuming && !draft && (
                <section className="card-body form-stack" aria-labelledby={`${id}-resume`}>
                    <h2 id={`${id}-resume`} className="title-card label-icon">
                        <AppIcon name="history" />
                        {t('posts.resume_title')}
                    </h2>
                    <p className="break-words">{resume.excerpt || t('posts.no_words')}</p>
                    <p className="muted">
                        <When text="posts.saved_on" at={resume.updatedAt} time />
                    </p>
                    <div className="flex flex-wrap gap-2">
                        <Link
                            href={`/posts/${resume.id}/edit${from ? `?from=${encodeURIComponent(from)}` : ''}`}
                            className={buttonClass()}
                        >
                            <AppIcon name="edit" />
                            {t('posts.resume')}
                        </Link>
                        <Button type="button" variant="secondary" icon="create" onClick={() => setResuming(false)}>
                            {t('posts.start_new')}
                        </Button>
                    </div>
                </section>
            )}

            <section
                className={full ? 'composer composer-full' : 'composer card-body'}
                onKeyDown={(event) => {
                    if (full && event.key === 'Escape' && !details && !question) setFull(false);
                }}
            >
                <Form
                    title={t(draft ? 'posts.edit_title' : 'posts.compose_title')}
                    icon="posts"
                    level={1}
                    onSubmit={() => publish()}
                >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                        <p className="flex min-w-0 items-center gap-2">
                            <Avatar
                                user={identities.find((it) => it.key === identity) ?? identities[0]}
                                className="avatar-small"
                            />
                            <span className="min-w-0 break-words">
                                {t('posts.publishing_as', {
                                    name: identities.find((it) => it.key === identity)?.name ?? '',
                                })}
                            </span>
                        </p>
                        <Button
                            type="button"
                            variant="secondary"
                            icon={full ? 'narrower' : 'wider'}
                            aria-pressed={full}
                            onClick={() => setFull(!full)}
                        >
                            {t(full ? 'posts.leave_full' : 'posts.full_screen')}
                        </Button>
                    </div>
                    {identities.length > 1 && (
                        <Select
                            label={t('posts.identity')}
                            icon="user"
                            value={identity}
                            options={identities.map((it) => ({ value: it.key, label: it.name, icon: 'user' }))}
                            onChange={setIdentity}
                        />
                    )}

                    <PostText
                        value={text}
                        onChange={setText}
                        max={maxChars}
                        error={errors.blocks}
                        describedBy={`${id}-count`}
                        inputRef={textarea}
                    />
                    <p id={`${id}-count`} className={over > 0 ? 'field-error' : 'muted'}>
                        {t('posts.characters', { count: length, max: maxChars })}
                    </p>
                    <ErrorText>{errors.version}</ErrorText>

                    {pictures.length > 0 && (
                        <ul className="rows" aria-label={t('posts.pictures')}>
                            {pictures.map((picture, index) => (
                                <li key={picture.media} className="form-stack py-3">
                                    <img
                                        src={picture.url}
                                        alt={picture.alt}
                                        width={picture.width}
                                        height={picture.height}
                                        className="post-picture"
                                    />
                                    <Field
                                        label={t('posts.picture_alt', { number: index + 1 })}
                                        icon="about"
                                        maxLength={300}
                                        value={picture.alt}
                                        onChange={(event) => describe(index, { alt: event.target.value })}
                                    />
                                    <Field
                                        label={t('posts.picture_caption', { number: index + 1 })}
                                        icon="edit"
                                        maxLength={300}
                                        value={picture.caption ?? ''}
                                        onChange={(event) => describe(index, { caption: event.target.value })}
                                    />
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="delete"
                                        onClick={() => {
                                            setPictures(pictures.filter((it) => it.media !== picture.media));
                                            setFingerprint(null);
                                        }}
                                    >
                                        {t('posts.picture_remove', { number: index + 1 })}
                                    </Button>
                                </li>
                            ))}
                        </ul>
                    )}
                    {pictures.length < maxImages && (
                        <FilePicker
                            label={t('posts.add_picture')}
                            name="image"
                            accept="image/jpeg,image/png,image/webp"
                            maxBytes={8 * 1024 * 1024}
                            value={file}
                            onChange={upload}
                            error={errors.image}
                        />
                    )}
                    {action.running === 'picture' && (
                        <div>
                            <progress
                                className="progress"
                                max={100}
                                value={sending}
                                aria-label={t('posts.uploading')}
                            />
                            <Skeleton shape="post" />
                        </div>
                    )}

                    <Select
                        label={t('posts.language')}
                        icon="everyone"
                        value={language}
                        options={languages.map((code) => ({
                            value: code,
                            label: t(`language.${code}` as Key),
                            icon: 'everyone',
                        }))}
                        onChange={setLanguage}
                        error={errors.language}
                    />
                    {topics.length > 0 && (
                        <fieldset className="grid grid-cols-2 gap-x-3 sm:grid-cols-3">
                            <legend className="label">{t('posts.topics')}</legend>
                            {topics.map((topic) => (
                                <Checkbox
                                    key={topic}
                                    label={t(`interest.${topic}` as Key)}
                                    checked={chosen.includes(topic)}
                                    onChange={(event) =>
                                        setChosen(
                                            event.target.checked
                                                ? [...chosen, topic]
                                                : chosen.filter((it) => it !== topic),
                                        )
                                    }
                                />
                            ))}
                        </fieldset>
                    )}
                    <ErrorText>{errors.topics}</ErrorText>

                    <div className="composer-bar">
                        <div className="composer-audience">
                            <AudienceChoice
                                label={t('posts.audience')}
                                name="audience"
                                value={choice.audience}
                                onChange={(audience) => change({ ...choice, audience })}
                                error={errors.choice}
                            />
                        </div>
                        <Button type="button" variant="secondary" icon="settings" onClick={() => setDetails(true)}>
                            {t('posts.audience_details')}
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="save"
                            busy={action.running === 'save'}
                            disabled={action.running !== null}
                            onClick={() => send('save')}
                        >
                            {t('posts.save_draft')}
                        </Button>
                        <Button
                            icon="send"
                            busy={action.running === 'publish'}
                            disabled={action.running !== null}
                            aria-disabled={reason ? true : undefined}
                            aria-describedby={reason ? `${id}-reason` : undefined}
                        >
                            {t('posts.publish')}
                        </Button>
                        {reason && (
                            <p id={`${id}-reason`} className="muted w-full">
                                {reason}
                            </p>
                        )}
                        <div className="w-full">
                            <ErrorText>{errors.fingerprint}</ErrorText>
                        </div>
                    </div>

                    <div className="flex flex-wrap gap-2">
                        <Button
                            type="button"
                            variant="secondary"
                            icon="clear"
                            disabled={text === '' && pictures.length === 0}
                            onClick={() => setQuestion({ kind: 'clear' })}
                        >
                            {t('posts.clear')}
                        </Button>
                        {draft && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="delete"
                                onClick={() => setQuestion({ kind: 'delete' })}
                            >
                                {t('posts.delete_draft')}
                            </Button>
                        )}
                        <Link href={back} className={buttonClass('secondary')}>
                            <AppIcon name="back" />
                            {t('posts.close')}
                        </Link>
                    </div>
                </Form>
            </section>

            <Dialog open={details} title={t('posts.audience')} icon="lock" onClose={() => setDetails(false)}>
                <AudienceDetails
                    choice={choice}
                    onChange={change}
                    keepMembers={keepMembers}
                    onKeepMembers={(keep) => {
                        setKeepMembers(keep);
                        setFingerprint(null);
                    }}
                    circles={circles}
                    friends={people}
                    post={draft?.id}
                    shownPost={shownPost}
                    media={pictures.map((picture) => picture.media)}
                    onFingerprint={setFingerprint}
                    onDone={() => setDetails(false)}
                />
            </Dialog>

            <ConfirmDialog
                open={question?.kind === 'widen'}
                title={t('posts.widen_title')}
                text={question?.kind === 'widen' ? question.text : ''}
                confirmLabel={t('posts.widen_confirm')}
                icon="send"
                variant="primary"
                busy={action.running === 'publish'}
                onConfirm={() => publish(true)}
                onClose={() => setQuestion(null)}
            />
            <ConfirmDialog
                open={question?.kind === 'clear'}
                title={t('posts.clear_title')}
                text={t(draft ? 'posts.clear_text_draft' : 'posts.clear_text')}
                confirmLabel={t('posts.clear')}
                icon="clear"
                busy={action.running === 'save'}
                onConfirm={clear}
                onClose={() => setQuestion(null)}
            />
            <ConfirmDialog
                open={question?.kind === 'delete'}
                title={t('posts.delete_draft_title')}
                text={t('posts.delete_draft_text')}
                confirmLabel={t('posts.delete_draft')}
                icon="delete"
                busy={action.running === 'delete'}
                onConfirm={() => {
                    leaving.current = true;
                    router.delete(`/posts/${draft!.id}`, action.track('delete', { data: { from } }));
                }}
                onClose={() => setQuestion(null)}
            />
            <Dialog
                open={question?.kind === 'leave'}
                title={t('posts.leave_title')}
                icon="about"
                onClose={() => setQuestion(null)}
            >
                <p className="muted">{t('posts.leave_text')}</p>
                <div className="flex flex-wrap justify-end gap-2">
                    <Button
                        type="button"
                        variant="secondary"
                        icon="edit"
                        data-initial-focus
                        onClick={() => setQuestion(null)}
                    >
                        {t('posts.keep_editing')}
                    </Button>
                    <Button
                        type="button"
                        variant="danger"
                        icon="delete"
                        onClick={() => question?.kind === 'leave' && leave(question.to)}
                    >
                        {t('posts.discard_changes')}
                    </Button>
                    <Button
                        type="button"
                        icon="save"
                        busy={action.running === 'save'}
                        onClick={() => {
                            if (question?.kind !== 'leave') return;
                            const to = question.to;
                            send('save', {}, () => leave(to));
                        }}
                    >
                        {t('posts.save_draft')}
                    </Button>
                </div>
            </Dialog>
        </AppLayout>
    );
}
