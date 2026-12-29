import { router, usePage } from '@inertiajs/react';
import { useCallback, useEffect, useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { RadioGroup, Switch } from '../Choice';
import { Dialog } from '../Dialog';
import { FilePicker } from '../FilePicker';
import { Form } from '../Form';
import { Skeleton } from '../Loading';
import { Select } from '../Select';
import { Button, ErrorText, Field, TextArea } from '../ui';

interface Editing {
    addresses: string[];
    url: string | null;
    enabled: boolean;
    variant: string;
    position: string;
    title: string;
    description: string;
    hasCover: boolean;
    coverAlt: string;
    status: 'manual' | 'pending' | 'ready' | 'failed' | 'forbidden' | null;
    fetchedAt: string | null;
    previews: boolean;
}

const LOOK_AGAIN_MS = 3000;
/** A page that has not answered after this many looks is left until the dialog is opened again. */
const LOOKS = 10;

/** The card of one of a post's addresses, chosen and dressed by its author. */
export function CardDialog({ post, open, onClose }: { post: string; open: boolean; onClose: () => void }) {
    const t = useT();

    return (
        <Dialog open={open} title={t('link_card.title')} icon="link" onClose={onClose}>
            <CardLoader post={post} />
        </Dialog>
    );
}

function CardLoader({ post }: { post: string }) {
    const t = useT();
    const [state, setState] = useState<{ editing: Editing | null; loaded: number } | 'loading' | 'failed'>('loading');
    const [version, setVersion] = useState(0);
    const reload = useCallback(() => setVersion((value) => value + 1), []);
    // The answer of a page asked on the queue: the fields being written stay as they are.
    const [awaited, setAwaited] = useState<{ fetchedAt: string | null; looks: number } | null>(null);
    const editing = typeof state === 'object' ? state.editing : null;
    const waiting =
        editing?.previews === true &&
        (editing.status === 'pending' || (awaited !== null && editing.fetchedAt === awaited.fetchedAt));
    const looks = awaited?.looks ?? 0;

    useEffect(() => {
        if (!waiting || looks >= LOOKS) return;
        const stop = new AbortController();
        const timer = window.setTimeout(() => {
            const counted = () =>
                setAwaited((value) => ({
                    fetchedAt: value?.fetchedAt ?? editing?.fetchedAt ?? null,
                    looks: looks + 1,
                }));
            if (document.hidden) {
                counted();
                return;
            }
            fetch(`/posts/${post}/link-card`, {
                headers: { Accept: 'application/json' },
                credentials: 'same-origin',
                signal: stop.signal,
            })
                .then((answer) => (answer.ok ? answer.json() : Promise.reject(new Error())))
                .then((next: Editing | null) => {
                    setState((value) => (typeof value === 'object' ? { ...value, editing: next } : value));
                    counted();
                })
                .catch(() => {
                    if (!stop.signal.aborted) counted();
                });
        }, LOOK_AGAIN_MS);

        return () => {
            window.clearTimeout(timer);
            stop.abort();
        };
    }, [post, waiting, looks, editing?.fetchedAt]);

    useEffect(() => {
        const stop = new AbortController();
        fetch(`/posts/${post}/link-card`, {
            headers: { Accept: 'application/json' },
            credentials: 'same-origin',
            signal: stop.signal,
        })
            .then((answer) => (answer.ok ? answer.json() : Promise.reject(new Error())))
            .then((editing: Editing | null) => setState({ editing, loaded: version }))
            .catch(() => {
                if (!stop.signal.aborted) setState('failed');
            });

        return () => stop.abort();
    }, [post, version]);

    if (state === 'loading') return <Skeleton shape="form" />;
    if (state === 'failed') {
        return (
            <div className="form-stack">
                <p className="field-error">{t('link_card.load_failed')}</p>
                <Button
                    type="button"
                    variant="secondary"
                    icon="refresh"
                    onClick={() => {
                        setState('loading');
                        reload();
                    }}
                >
                    {t('state.retry')}
                </Button>
            </div>
        );
    }
    if (!state.editing) return <p className="muted">{t('link_card.no_address')}</p>;

    // Keyed by the fetch it shows: the fields start again only once the new values are here.
    const asked = (fetchedAt: string | null) => {
        setAwaited({ fetchedAt, looks: 0 });
        reload();
    };

    return (
        <>
            {waiting && looks < LOOKS && <Skeleton shape="list" />}
            <CardForm key={state.loaded} post={post} editing={state.editing} reload={reload} asked={asked} />
        </>
    );
}

function CardForm({
    post,
    editing,
    reload,
    asked,
}: {
    post: string;
    editing: Editing;
    reload: () => void;
    /** A refresh was asked for: its answer comes later. */
    asked: (fetchedAt: string | null) => void;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'save' | 'cover' | 'uncover' | 'remove' | 'refresh'>();
    const [url, setUrl] = useState(editing.url ?? editing.addresses[0] ?? '');
    const [enabled, setEnabled] = useState(editing.enabled);
    const [variant, setVariant] = useState(editing.variant);
    const [position, setPosition] = useState(editing.position);
    const [title, setTitle] = useState(editing.title);
    const [description, setDescription] = useState(editing.description);
    const [cover, setCover] = useState<File | null>(null);
    const [alt, setAlt] = useState(editing.coverAlt);
    const saved = editing.url !== null;
    const at = `/posts/${post}/link-card`;
    const options = (name: 'save' | 'cover' | 'uncover' | 'remove' | 'refresh') =>
        action.track(name, { preserveScroll: true, preserveState: true, onSuccess: reload });

    return (
        <div className="form-stack">
            <Form
                title={t('link_card.form')}
                level={3}
                onSubmit={() =>
                    router.put(at, { url, enabled, variant, position, title, description }, options('save'))
                }
            >
                <Select
                    label={t('link_card.address')}
                    icon="link"
                    value={url}
                    options={[...new Set([...editing.addresses, ...(editing.url ? [editing.url] : [])])].map(
                        (value) => ({ value, label: value, icon: 'link' }),
                    )}
                    onChange={setUrl}
                    error={errors.url}
                />
                <Switch
                    label={t('link_card.enabled')}
                    icon="link"
                    checked={enabled}
                    onChange={(event) => setEnabled(event.target.checked)}
                />
                <RadioGroup
                    label={t('link_card.variant')}
                    name="card-variant"
                    value={variant}
                    options={[
                        { value: 'wide', label: t('link_card.wide'), icon: 'wider' },
                        { value: 'narrow', label: t('link_card.narrow'), icon: 'narrower' },
                    ]}
                    onChange={setVariant}
                    error={errors.variant}
                />
                <RadioGroup
                    label={t('link_card.position')}
                    name="card-position"
                    value={position}
                    options={[
                        { value: 'below', label: t('link_card.below'), icon: 'posts' },
                        { value: 'above', label: t('link_card.above'), icon: 'link' },
                    ]}
                    onChange={setPosition}
                />
                <Field
                    label={t('link_card.heading')}
                    icon="edit"
                    value={title}
                    maxLength={200}
                    onChange={(event) => setTitle(event.target.value)}
                    error={errors.title}
                />
                <TextArea
                    label={t('link_card.description')}
                    icon="edit"
                    value={description}
                    maxLength={500}
                    onChange={(event) => setDescription(event.target.value)}
                    error={errors.description}
                />
                <p className="muted">{t(editing.previews ? 'link_card.previews_on' : 'link_card.previews_off')}</p>
                {editing.status === 'failed' && <p className="field-error">{t('link_card.failed')}</p>}
                {editing.status === 'forbidden' && <p className="muted">{t('link_card.forbidden')}</p>}
                <Button icon="done" busy={action.running === 'save'}>
                    {t('link_card.save')}
                </Button>
            </Form>

            {saved && (
                <Form
                    title={t('link_card.cover_form')}
                    level={3}
                    onSubmit={() => {
                        if (cover) {
                            router.post(
                                `${at}/cover`,
                                { image: cover, alt },
                                { ...options('cover'), forceFormData: true },
                            );
                        }
                    }}
                >
                    <FilePicker
                        label={t('link_card.cover')}
                        accept="image/png,image/jpeg,image/webp"
                        maxBytes={8 * 1024 * 1024}
                        value={cover}
                        onChange={setCover}
                        error={errors.image}
                        preview
                    />
                    <Field
                        label={t('link_card.alt')}
                        icon="edit"
                        value={alt}
                        maxLength={300}
                        required
                        onChange={(event) => setAlt(event.target.value)}
                        error={errors.alt}
                    />
                    <Button icon="done" busy={action.running === 'cover'} disabled={!cover || alt.trim() === ''}>
                        {t('link_card.cover_save')}
                    </Button>
                </Form>
            )}

            {saved && (
                <div className="flex flex-wrap gap-2">
                    {editing.hasCover && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="clear"
                            busy={action.running === 'uncover'}
                            onClick={() => router.delete(`${at}/cover`, options('uncover'))}
                        >
                            {t('link_card.cover_remove')}
                        </Button>
                    )}
                    {editing.previews && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            busy={action.running === 'refresh'}
                            onClick={() =>
                                router.post(
                                    `${at}/refresh`,
                                    {},
                                    action.track('refresh', {
                                        preserveScroll: true,
                                        preserveState: true,
                                        onSuccess: () => asked(editing.fetchedAt),
                                    }),
                                )
                            }
                        >
                            {t('link_card.refresh')}
                        </Button>
                    )}
                    <Button
                        type="button"
                        variant="secondary"
                        icon="delete"
                        busy={action.running === 'remove'}
                        onClick={() => router.delete(at, options('remove'))}
                    >
                        {t('link_card.remove')}
                    </Button>
                </div>
            )}
            <ErrorText>{errors.version}</ErrorText>
        </div>
    );
}
