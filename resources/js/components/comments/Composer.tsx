import { router, usePage, useRemember } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { heldPicture, holdPicture } from '../../lib/heldPictures';
import { useT } from '../../lib/i18n';
import { BACKGROUND } from '../../lib/poll';
import { getJson } from '../../lib/send';
import { Checkbox } from '../Choice';
import { Dialog } from '../Dialog';
import { FilePicker } from '../FilePicker';
import { Form } from '../Form';
import { Button, ErrorText, Field, TextArea } from '../ui';
import type { Picked, ReplyView, ThreadMeta, ThreadProps } from './types';

/** How often a writer is told of replies that arrived meanwhile. */
const CHECK_EVERY = 20_000;
const PICTURES = 'image/jpeg,image/png,image/webp';
const PICTURE_BYTES = 8 * 1024 * 1024;

export interface Draft {
    body: string;
    anonymous: boolean;
    private: boolean;
    question: boolean;
    handles: string;
    alt: string;
    quote: Picked | null;
    /** Names this submission, so that sending it twice stores one reply. */
    token: string;
}

const empty: Draft = {
    body: '',
    anonymous: false,
    private: false,
    question: false,
    handles: '',
    alt: '',
    quote: null,
    token: '',
};

const newToken = () => `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;

export const draftKey = (post: string, parent: number | null) => `reply:${post}:${parent ?? 0}`;

/** What is selected within `element`, if the whole selection is in it. */
export function selectionWithin(element: Element | null) {
    const selection = window.getSelection();
    if (!element || !selection || selection.isCollapsed) return '';

    const inside = element.contains(selection.anchorNode) && element.contains(selection.focusNode);

    return inside ? selection.toString().trim() : '';
}

/** What the server keeps of a quote cut to one sentence, shown before it is sent. */
const firstSentence = (text: string) => /^[^\n]*?[.!?…](?=\s|$)|^[^\n]*/.exec(text.trim())?.[0] ?? text;

/** The lines of the post as it stands on the page. */
const postLines = () =>
    (document.querySelector<HTMLElement>('[data-post-text]')?.innerText ?? '')
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line !== '');

interface Status {
    added: number;
    parentOpen: boolean;
    closed: ThreadMeta['closed'];
}

export function Composer({
    post,
    parent,
    meta,
    picked,
    onPick,
    onDone,
    onCollapse,
    onShowNew,
    autoFocus = false,
}: {
    post: string;
    parent: ReplyView | null;
    meta: ThreadMeta;
    /** Words chosen on the page since the form was opened. */
    picked: Picked | null;
    onPick: () => void;
    onDone: (written: number | null) => void;
    /** `kept` tells whether something typed stays behind. */
    onCollapse: (kept: boolean) => void;
    onShowNew: () => void;
    autoFocus?: boolean;
}) {
    const t = useT();
    const [draft, setDraft] = useRemember<Draft>(empty, draftKey(post, parent?.id ?? null));
    const pictureKey = `${usePage().props.user?.id ?? 0}:${draftKey(post, parent?.id ?? null)}`;
    const [picture, setChosen] = useState<File | null>(() => heldPicture(pictureKey));
    const setPicture = (next: File | null) => {
        holdPicture(pictureKey, next);
        setChosen(next);
    };
    const [preview, setPreview] = useState<string>();
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [busy, setBusy] = useState(false);
    // Moved to answer the post itself, with the words typed so far.
    const [loose, setLoose] = useState(false);
    const answered = loose ? null : parent;
    // Replies up to this one are on the page already.
    const since = useRef(meta.latest);
    const [arrived, setArrived] = useState(0);
    const [choosing, setChoosing] = useState<string[] | null>(null);
    const selected = useRef('');
    const length = Array.from(draft.body).length;
    const typing = draft.body.trim() !== '';
    // Anything put into the form is worth coming back to.
    const begun =
        typing || picture !== null || draft.quote !== null || draft.handles.trim() !== '' || draft.alt.trim() !== '';
    const change = (next: Partial<Draft>) => setDraft((current) => ({ ...current, ...next }));
    /** Empties the form. Written down at once: the form is about to close. */
    const clear = () => {
        router.remember(empty, draftKey(post, parent?.id ?? null));
        setDraft(empty);
        setPicture(null);
    };

    useEffect(() => {
        since.current = meta.latest;
        setArrived(0);
    }, [meta.latest]);

    useEffect(() => {
        if (!picked) return;

        setDraft((current) => ({ ...current, quote: picked }));
        onPick();
    }, [picked, onPick, setDraft]);

    useEffect(() => {
        if (!picture || !URL.createObjectURL) return setPreview(undefined);

        const url = URL.createObjectURL(picture);
        setPreview(url);

        return () => URL.revokeObjectURL(url);
    }, [picture]);

    const status = () => {
        const query = new URLSearchParams({ after: String(since.current) });
        if (answered) query.set('parent', String(answered.id));

        return getJson<Status>(`/posts/${post}/thread-status?${query}`, BACKGROUND);
    };

    useEffect(() => {
        if (!typing) return;

        const timer = setInterval(() => {
            if (document.hidden) return;

            void status().then(
                ({ data }) => data && setArrived(data.added),
                () => {},
            );
        }, CHECK_EVERY);

        return () => clearInterval(timer);
        // Only the start and the end of typing restart the clock.
    }, [typing]);

    const submit = async () => {
        setBusy(true);
        setErrors({});
        // Asked first, so that a closed branch is told of before anything is uploaded. Without an
        // answer the reply is sent all the same: the server checks again.
        const open = await status().then(
            ({ data }) => data,
            () => null,
        );
        const reason = open?.closed
            ? t(`comments.closed_${open.closed}`)
            : open && !open.parentOpen
              ? t('comments.parent_gone')
              : null;
        if (reason) {
            setErrors({ body: reason });
            setBusy(false);

            return;
        }
        const token = draft.token || newToken();
        change({ token });
        router.post(
            `/posts/${post}/comments`,
            {
                client_token: token,
                body: draft.body,
                ...(answered ? { parent: answered.id } : {}),
                private: draft.private,
                anonymous: draft.anonymous,
                question: !answered && draft.question,
                handles: draft.handles,
                ...(draft.quote
                    ? {
                          quote_text: draft.quote.text,
                          quote_short: draft.quote.short,
                          ...(draft.quote.source ? { quote_source: draft.quote.source } : {}),
                      }
                    : {}),
                ...(picture ? { image: picture, image_alt: draft.alt } : {}),
            },
            {
                forceFormData: true,
                preserveScroll: true,
                preserveState: true,
                // Not the branches: a refusal would cut them to the first page and close this
                // form. They are asked for once the reply is stored.
                only: ['thread'],
                onSuccess: (page) => {
                    clear();
                    onDone((page.props as ThreadProps).thread?.written ?? null);
                },
                onError: (failed) => {
                    setErrors(failed);
                    // The earlier words were taken; these are a new reply.
                    if (failed.client_token) change({ token: '' });
                },
                onFinish: () => setBusy(false),
            },
        );
    };

    const title = !answered
        ? t('comments.reply_to_post')
        : answered.anonymous
          ? t('comments.reply_to_anonymous')
          : t('comments.reply_to', { name: answered.author?.name ?? '' });

    return (
        <div className="composer card-body form-stack">
            <Form title={title} icon="reply" level={3} onSubmit={() => void submit()}>
                {/* The post author has no private reply to the post, so theirs stays in the branch. */}
                {answered && !(answered.private && meta.postAuthor) && (
                    <Button
                        type="button"
                        variant="link"
                        icon="move-up"
                        onClick={() => {
                            // Words meant for a private branch stay private outside it.
                            if (answered.private) change({ private: true });
                            setLoose(true);
                        }}
                    >
                        {t('comments.to_post_instead')}
                    </Button>
                )}
                {draft.quote && (
                    <figure className="reply-quote">
                        <figcaption className="muted">
                            {t(draft.quote.source ? 'comments.quote_of_reply' : 'comments.quote_of_post')}
                        </figcaption>
                        <blockquote className="whitespace-pre-wrap break-words">
                            {draft.quote.short ? firstSentence(draft.quote.text) : draft.quote.text}
                        </blockquote>
                        <Checkbox
                            label={t('comments.quote_first_sentence')}
                            checked={draft.quote.short}
                            onChange={(event) => change({ quote: { ...draft.quote!, short: event.target.checked } })}
                        />
                        <Button type="button" variant="link" icon="clear" onClick={() => change({ quote: null })}>
                            {t('comments.quote_remove')}
                        </Button>
                    </figure>
                )}
                <ErrorText>{errors.quote_text}</ErrorText>
                <TextArea
                    label={t('comments.body')}
                    icon="messages"
                    value={draft.body}
                    error={errors.body ?? errors.parent ?? errors.client_token}
                    data-autofocus={autoFocus || undefined}
                    autoFocus={autoFocus}
                    onChange={(event) => change({ body: event.target.value })}
                    onPaste={(event) => {
                        const file = [...event.clipboardData.files].find((item) => PICTURES.includes(item.type));
                        if (!file) return;

                        event.preventDefault();
                        setPicture(file);
                    }}
                />
                <p className={length > meta.limit ? 'field-error' : 'muted'} aria-live="polite">
                    {t('comments.length', { count: length, max: meta.limit })}
                </p>
                {length > meta.limit && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="collapse"
                        onClick={() => change({ body: Array.from(draft.body).slice(0, meta.limit).join('') })}
                    >
                        {t('comments.trim')}
                    </Button>
                )}
                {arrived > 0 && (
                    <div role="status" className="alert-info">
                        <span>{t('comments.new_since', { count: arrived })}</span>
                        <Button
                            type="button"
                            variant="link"
                            icon="refresh"
                            onClick={() => {
                                setArrived(0);
                                onShowNew();
                            }}
                        >
                            {t('comments.show_new')}
                        </Button>
                    </div>
                )}
                <div className="flex flex-wrap gap-2">
                    <Button
                        type="button"
                        variant="secondary"
                        icon="quote"
                        // Read before the press takes the selection away.
                        onPointerDown={() => {
                            selected.current = selectionWithin(document.querySelector('[data-post-text]'));
                        }}
                        onClick={() => {
                            const text = selected.current;
                            selected.current = '';
                            if (text) change({ quote: { source: null, text, short: false } });
                            else setChoosing(postLines());
                        }}
                    >
                        {t('comments.quote_post')}
                    </Button>
                </div>
                <FilePicker
                    label={t('comments.add_picture')}
                    accept={PICTURES}
                    maxBytes={PICTURE_BYTES}
                    hint={t('comments.picture_hint')}
                    value={picture}
                    onChange={setPicture}
                    error={errors.image}
                />
                {preview && <img src={preview} alt="" className="reply-picture" />}
                {picture && (
                    <Field
                        label={t('comments.picture_alt')}
                        icon="photo"
                        value={draft.alt}
                        maxLength={200}
                        error={errors.image_alt}
                        onChange={(event) => change({ alt: event.target.value })}
                    />
                )}
                <Field
                    label={t('comments.also_name')}
                    icon="at"
                    value={draft.handles}
                    maxLength={400}
                    autoComplete="off"
                    autoCapitalize="none"
                    error={errors.handles}
                    onChange={(event) => change({ handles: event.target.value })}
                />
                <p className="muted">{t('comments.also_hint')}</p>
                {!answered && (
                    <Checkbox
                        label={t('comments.ask')}
                        icon="unknown"
                        checked={draft.question}
                        onChange={(event) => change({ question: event.target.checked })}
                    />
                )}
                <Checkbox
                    label={t('comments.anonymous')}
                    icon="hide"
                    checked={draft.anonymous}
                    onChange={(event) => change({ anonymous: event.target.checked })}
                />
                {answered?.private ? (
                    <p className="muted">{t('comments.private_branch')}</p>
                ) : (
                    !meta.postAuthor && (
                        <Checkbox
                            label={t('comments.private')}
                            icon="lock"
                            checked={draft.private}
                            onChange={(event) => change({ private: event.target.checked })}
                        />
                    )
                )}
                <div className="flex flex-wrap items-center gap-2">
                    <Button icon="send" busy={busy}>
                        {t('comments.publish')}
                    </Button>
                    <Button type="button" variant="secondary" icon="collapse" onClick={() => onCollapse(begun)}>
                        {t('comments.collapse_draft')}
                    </Button>
                    <Button
                        type="button"
                        variant="link"
                        icon="delete"
                        onClick={() => {
                            clear();
                            onCollapse(false);
                        }}
                    >
                        {t('comments.discard')}
                    </Button>
                </div>
            </Form>
            <Dialog
                open={choosing !== null}
                title={t('comments.quote_choose')}
                icon="quote"
                onClose={() => setChoosing(null)}
            >
                <ul className="form-stack">
                    {choosing?.map((line, index) => (
                        <li key={index}>
                            <button
                                type="button"
                                className="quote-line"
                                onClick={() => {
                                    change({ quote: { source: null, text: line, short: false } });
                                    setChoosing(null);
                                }}
                            >
                                {line}
                            </button>
                        </li>
                    ))}
                </ul>
                {choosing?.length === 0 && <p className="muted">{t('comments.quote_nothing')}</p>}
            </Dialog>
        </div>
    );
}
