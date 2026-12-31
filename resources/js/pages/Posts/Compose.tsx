import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useId, useRef, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { ConfirmDialog, Dialog } from '../../components/Dialog';
import { FilePicker } from '../../components/FilePicker';
import { Form } from '../../components/Form';
import { Pending, Skeleton } from '../../components/Loading';
import { AudienceChoice, AudienceDetails } from '../../components/posts/AudienceDetails';
import { ConflictResolver, resolved, type Conflict } from '../../components/posts/ConflictResolver';
import {
    blocksLength,
    forSave,
    freshKey,
    mapPictures,
    mediaOf,
    picturesOf,
    placePicture,
    pollsOf,
    plainText,
    type SentBlock,
} from '../../components/posts/blocks';
import { BlockEditor } from '../../components/posts/editor/BlockEditor';
import type { PictureSpot } from '../../components/posts/editor/commands';
import type { BlockRules } from '../../components/posts/editor/palette';
import { PollEditor } from '../../components/posts/PollEditor';
import { CardDialog } from '../../components/posts/CardDialog';
import type { CardView } from '../../components/posts/LinkCard';
import { hasAddress, withoutTracking } from '../../components/posts/links';
import { PostArticle } from '../../components/posts/PostArticle';
import { ScheduleDialog } from '../../components/posts/ScheduleDialog';
import { scheduleProblem } from '../../components/posts/problems';
import { paragraphs } from '../../components/posts/text';
import {
    choiceInput,
    postAudienceIcons,
    type Choice,
    type PictureBlock,
    type PostBlock,
} from '../../components/posts/types';
import { Select } from '../../components/Select';
import { Avatar, Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLeaveGuard } from '../../lib/leave';
import { sendJson } from '../../lib/send';
import type { CircleSummary, PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';
import { useSave } from '../../lib/lookup';

export interface Draft {
    id: string;
    version: number;
    clientId: string;
    blocks: PostBlock[];
    pictures: PictureBlock[];
    choice: Choice;
    language: string;
    topics: string[];
    /** Why it did not go out at its scheduled time. */
    scheduleProblem?: string | null;
    linkCard?: CardView | null;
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
    /** Kinds of block the author uses most, first. */
    blockUses?: string[];
    blockRules?: BlockRules;
}

/** A picture uploaded for an answer of a poll, which is no block of its own. */
const forAnswer = (picture: PictureBlock) => picture.key.startsWith('opt_');

/** Puts the pictures uploaded for answers where they belong. */
const answered = (blocks: PostBlock[], pictures: PictureBlock[]): PostBlock[] =>
    blocks.map((block) =>
        block.type === 'poll'
            ? {
                  ...block,
                  options: block.options.map((option) => {
                      const found = pictures.find((picture) => picture.key === `opt_${option.key}`);

                      return found
                          ? {
                                ...option,
                                media: found.media,
                                url: found.url,
                                width: found.width,
                                height: found.height,
                            }
                          : option;
                  }),
              }
            : block,
    );

/** The blocks of the draft, then pictures uploaded and not yet named by a saved block. */
function blocksOfDraft(draft: Draft): PostBlock[] {
    const named = new Set(mediaOf(draft.blocks));
    const loose = draft.pictures.filter((picture) => !named.has(picture.media) && !forAnswer(picture));

    return [...draft.blocks, ...loose];
}

/** Text shared from elsewhere, a block to a paragraph. */
const blocksOfText = (text: string): PostBlock[] =>
    paragraphs(text).map((part) => ({ type: 'paragraph', key: freshKey(), text: part }));

/** A paste this long keeps the text as it was, to go back to. */
export const LARGE_PASTE = 500;
/** The pause in typing after which the draft is saved. */
export const PAUSE = 1500;

type Saving = 'idle' | 'saving' | 'saved' | 'failed';

interface Saved {
    id: string;
    version: number;
    savedAt: string;
    pictures: PictureBlock[];
}

type Question =
    | { kind: 'widen'; text: string }
    | { kind: 'clear' }
    | { kind: 'delete' }
    | { kind: 'preview' }
    | { kind: 'schedule'; id: string; version: number }
    | { kind: 'card'; id: string }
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
    blockUses,
    blockRules,
}: ComposeProps) {
    const t = useT();
    const id = useId();
    const errors = usePage().props.errors;
    const action = useAction<'publish' | 'save' | 'picture' | 'delete'>();
    const area = useRef<HTMLElement>(null);
    const picker = useRef<HTMLDivElement>(null);
    const [composer] = useState(() => draft?.clientId ?? clientId);
    const [blocks, setBlocks] = useState<PostBlock[]>(() => (draft ? blocksOfDraft(draft) : blocksOfText(prefill)));
    const pictures = picturesOf(blocks);
    const [choice, setChoice] = useState<Choice>(() => draft?.choice ?? defaults);
    const [keepMembers, setKeepMembers] = useState(false);
    const [language, setLanguage] = useState(draft?.language ?? 'en');
    const [chosen, setChosen] = useState<string[]>(draft?.topics ?? []);
    const [identity, setIdentity] = useState(asked ?? identities[0]?.key ?? 'person');
    const [details, setDetails] = useState(false);
    const [full, setFull] = useState(false);
    const [file, setFile] = useState<File | null>(null);
    const pictureForm = useForm<Record<string, never>>({});
    // An upload that was cancelled or did not get through, kept to be sent again.
    const [unsent, setUnsent] = useState<{ picture: File; key: string; answer?: string } | null>(null);
    const [question, setQuestion] = useState<Question | null>(null);
    const [resuming, setResuming] = useState(true);
    // The readers and pictures the author last looked at; a change makes it stale.
    const [fingerprint, setFingerprint] = useState<string | null>(null);

    const snapshot = JSON.stringify([blocks, choice, language, chosen]);
    const [saved, setSaved] = useState(() =>
        JSON.stringify([
            draft ? blocksOfDraft(draft) : [],
            draft?.choice ?? defaults,
            draft?.language ?? 'en',
            draft?.topics ?? [],
        ]),
    );
    const dirty = snapshot !== saved;
    const unsaved = useRef(dirty);
    unsaved.current = dirty;
    const leaving = useRef(false);

    // The stored draft this composer writes to, once there is one, and its version.
    const [stored, setStored] = useState(() => (draft ? { id: draft.id, version: draft.version } : null));
    const post = useRef(stored);
    post.current = stored;
    const keep = (next: { id: string; version: number }) => {
        post.current = next;
        setStored(next);
    };
    // Only the composer's own visits move the version on. A page reloaded by a refused one
    // names what somebody else saved, and writing on from there would overwrite it.
    const adopted = (page: { props: unknown }) => (page.props as { draft?: Draft | null }).draft ?? null;

    // The text the server last acknowledged: a save that arrives late is merged from it.
    const acknowledged = useRef<PostBlock[]>(draft?.blocks ?? []);
    // The text before a large paste or a clearing, until a save has taken it along.
    const before = useRef<SentBlock[] | null>(null);
    const [saving, setSaving] = useState<Saving>('idle');
    const [savedAt, setSavedAt] = useState<string | null>(null);
    const [problem, setProblem] = useState<string | null>(null);
    const [conflict, setConflict] = useState<Conflict | null>(null);
    const running = useRef<Promise<void> | null>(null);
    const failed = useRef<string | null>(null);

    // Pictures that arrived with an upload join those on screen; removed ones do not return.
    const seen = useRef(new Set(mediaOf(blocks)));
    // Where a picture chosen in the block palette goes: kept by the key it is uploaded under.
    const spot = useRef<PictureSpot | null>(null);
    const spots = useRef(new Map<string, PictureSpot>());
    useEffect(() => {
        const fresh = (draft?.pictures ?? []).filter((picture) => !seen.current.has(picture.media));
        if (fresh.length === 0) return;
        for (const picture of fresh) seen.current.add(picture.media);
        setBlocks((current) =>
            fresh
                .filter((picture) => !forAnswer(picture))
                .reduce(
                    (all, picture) => placePicture(all, picture, spots.current.get(picture.key)),
                    answered(current, fresh.filter(forAnswer)),
                ),
        );
        setFingerprint(null);
    }, [draft?.pictures]);

    useLeaveGuard(unsaved, leaving, (to) => setQuestion({ kind: 'leave', to }));

    /**
     * "Keep today's members" turned the circles into names: the composer takes the stored
     * choice back, or the next save would expand the circles again as they are then.
     */
    const adoptKept = (sent: Choice, next: Choice) => {
        setKeepMembers(false);
        setChoice((current) => (JSON.stringify(current) === JSON.stringify(sent) ? next : current));
    };

    const payload = () => ({
        client_id: composer,
        version: post.current?.version,
        blocks: forSave(blocks),
        choice: choiceInput(choice, keepMembers),
        language,
        topics: chosen,
        as: identity,
        from,
        before: before.current,
    });

    const saver = useSave();
    /** Saves what is on screen without leaving the page. */
    const latest = useRef(snapshot);
    latest.current = snapshot;
    const autosave = () => {
        const sent = snapshot;
        const written = blocks;
        const carried = before.current;
        const [sentChoice, kept] = [choice, keepMembers];
        const run = async () => {
            setSaving('saving');
            document.documentElement.classList.add('is-loading');
            try {
                const at = post.current;
                const { status, data } = await saver.send<
                    Saved & {
                        conflict?: Conflict;
                        published?: boolean;
                        scheduled?: boolean;
                        errors?: Record<string, string[]>;
                        choice?: Choice;
                    }
                >(at ? 'PUT' : 'POST', at ? `/posts/${at.id}/draft` : '/posts/autosave', {
                    ...payload(),
                    base: forSave(acknowledged.current),
                });
                if (status === 409 && data?.conflict && latest.current !== sent) {
                    // Written on meanwhile: ask again, so that the merge holds what is on screen.
                    keep({ id: data.id, version: post.current?.version ?? 0 });
                    failed.current = sent;
                    setSaving('idle');

                    return;
                }
                if (status === 200 && data) {
                    keep({ id: data.id, version: data.version });
                    acknowledged.current = written;
                    if (kept && data.choice) {
                        const next = JSON.parse(sent) as unknown[];
                        next[1] = data.choice;
                        setSaved(JSON.stringify(next));
                        adoptKept(sentChoice, data.choice);
                    } else {
                        setSaved(sent);
                    }
                    setSavedAt(data.savedAt);
                    setSaving('saved');
                    setProblem(null);
                    failed.current = null;
                    if (before.current === carried) before.current = null;
                    // A picture's address changes when it is attached anew.
                    setBlocks((current) => {
                        const moved = (picture: PictureBlock) => {
                            const url = data.pictures.find((it) => it.media === picture.media)?.url;

                            return url && url !== picture.url ? url : null;
                        };
                        if (!picturesOf(current).some(moved)) return current;

                        return mapPictures(current, (picture) => ({ ...picture, url: moved(picture) ?? picture.url }));
                    });

                    return;
                }
                failed.current = sent;
                setSaving('failed');
                if (status === 409 && data?.conflict) {
                    // The version moves on only once the two are settled.
                    keep({ id: data.id, version: post.current?.version ?? 0 });
                    setConflict(data.conflict);
                    setProblem(t('posts.conflict_title'));
                } else if (status === 409 && data?.scheduled) {
                    setProblem(t('schedule.locked'));
                } else if (status === 409 && data?.published) {
                    setProblem(t('posts.already_published'));
                } else {
                    setProblem(Object.values(data?.errors ?? {})[0]?.[0] ?? t('posts.save_failed'));
                }
            } catch {
                failed.current = sent;
                setSaving('failed');
                setProblem(t('posts.save_failed'));
            } finally {
                document.documentElement.classList.remove('is-loading');
                running.current = null;
            }
        };
        running.current ??= run();

        return running.current;
    };

    const retry = () => {
        failed.current = null;
        void autosave();
    };

    const writing = useRef(autosave);
    writing.current = autosave;
    const worth = stored !== null || blocksLength(blocks) > 0 || mediaOf(blocks).length > 0;
    const paused = !dirty || !worth || conflict !== null || action.running !== null || question !== null;
    useEffect(() => {
        if (paused || saving === 'saving' || failed.current === snapshot) return;
        const timer = window.setTimeout(() => void writing.current(), PAUSE);

        return () => window.clearTimeout(timer);
    }, [snapshot, paused, saving]);

    // The last keystrokes go out with a page that is being closed.
    const parting = useRef<() => void>(() => {});
    parting.current = () => {
        const at = post.current;
        if (!at || !unsaved.current || leaving.current || conflict) return;
        void sendJson('PUT', `/posts/${at.id}/draft`, payload(), true).catch(() => {});
    };
    useEffect(() => {
        const part = () => parting.current();
        window.addEventListener('pagehide', part);

        return () => window.removeEventListener('pagehide', part);
    }, []);

    /** Takes the chosen sides of two versions onto the screen; they are saved from there. */
    const settle = (sides: Record<string, 'mine' | 'theirs' | 'both'>) => {
        if (!conflict) return;
        const files = [...conflict.pictures, ...pictures];
        const taken = resolved(conflict.pieces, sides, freshKey) as PostBlock[];
        setBlocks(
            mapPictures(taken, (picture) => {
                const file = files.find((it) => it.media === picture.media);

                return file ? { ...file, ...picture, url: file.url, width: file.width, height: file.height } : null;
            }),
        );
        // What was not changed here follows what was saved elsewhere.
        const [, lastChoice, lastLanguage, lastTopics] = JSON.parse(saved) as [unknown, Choice, string, string[]];
        if (JSON.stringify(choice) === JSON.stringify(lastChoice)) setChoice(conflict.choice);
        if (language === lastLanguage) setLanguage(conflict.language);
        if (JSON.stringify(chosen) === JSON.stringify(lastTopics)) setChosen(conflict.topics);
        setFingerprint(null);
        keep({ id: post.current!.id, version: conflict.version });
        acknowledged.current = conflict.theirs;
        // What the server holds is not what is on screen now, whatever was chosen.
        setSaved(JSON.stringify([null, conflict.choice, conflict.language, conflict.topics]));
        failed.current = null;
        setSaving('idle');
        setProblem(null);
        setConflict(null);
    };

    const length = blocksLength(blocks);
    const over = length - maxChars;
    const reason =
        over > 0
            ? t('posts.reason_long', { count: over })
            : length === 0 && mediaOf(blocks).length === 0
              ? t('posts.reason_empty')
              : null;
    const back = from ?? '/feed';
    // A named person who is not a friend still has to be visible to be removed.
    const people = [...friends, ...named.filter((person) => !friends.some((friend) => friend.id === person.id))];
    const author = identities.find((it) => it.key === identity) ?? identities[0];
    const shownPost = {
        id: stored?.id ?? '',
        author: { id: 0, name: author.name, handle: '', avatarUrl: author.avatarUrl },
        blocks,
        language,
        topics: chosen,
        stage: 'draft' as const,
        publishedAt: null,
        editedAt: null,
        editNote: null,
        historyPublic: false,
        coauthors: [],
        linkCard: draft?.linkCard ?? null,
    };

    const change = (next: Choice) => {
        setChoice(next);
        setFingerprint(null);
    };

    const send = async (name: 'publish' | 'save', extra: { confirm_widening?: boolean } = {}, done?: () => void) => {
        // One write at a time: the version to send is the one the last save answered.
        await running.current;
        const publish = name === 'publish';
        const sent = snapshot;
        const written = blocks;
        const [sentChoice, kept] = [choice, keepMembers];
        const data = {
            ...payload(),
            publish,
            fingerprint: publish ? fingerprint : null,
            confirm_widening: extra.confirm_widening ?? false,
        };
        const options = action.track(name, {
            preserveState: true,
            preserveScroll: true,
            onSuccess: (page) => {
                const next = adopted(page);
                if (next) keep({ id: next.id, version: next.version });
                if (kept && next) {
                    const taken = JSON.parse(sent) as unknown[];
                    taken[1] = next.choice;
                    setSaved(JSON.stringify(taken));
                    adoptKept(sentChoice, next.choice);
                } else {
                    setSaved(sent);
                }
                unsaved.current = false;
                before.current = null;
                acknowledged.current = written;
                setSaving('saved');
                setProblem(null);
                setQuestion(null);
                done?.();
            },
            onError: (refused) => {
                setQuestion(refused.confirm_widening ? { kind: 'widen', text: refused.confirm_widening } : null);
                // What was looked at is no longer what would be published.
                if (refused.fingerprint) setFingerprint(null);
                // Saved from somewhere else meanwhile: ask for both versions.
                if (refused.version) void writing.current();
            },
        });
        const at = post.current;
        if (at) router.patch(`/posts/${at.id}`, data, options);
        else router.post('/posts', data, options);
    };

    const publish = (confirmed = false) => {
        if (reason) return area.current?.focus();
        void send('publish', { confirm_widening: confirmed });
    };

    /** The last look before it goes out. */
    const review = () => {
        if (reason) return area.current?.focus();
        setQuestion({ kind: 'preview' });
    };

    /** Stores what is on screen, then asks when it should go out. */
    const plan = async () => {
        if (reason) return area.current?.focus();
        setQuestion(null);
        await running.current;
        if (unsaved.current || !post.current) await writing.current();
        const at = post.current;
        if (failed.current === null && at) setQuestion({ kind: 'schedule', ...at });
    };

    /** Stores what is on screen, so that the card can find its address there. */
    const dress = async () => {
        setQuestion(null);
        await running.current;
        if (unsaved.current || !post.current) await writing.current();
        const at = post.current;
        if (failed.current === null && at) setQuestion({ kind: 'card', id: at.id });
    };

    /** Takes a picture for the post, or for one answer of a poll. */
    const upload = async (picture: File | null, answer?: string, again?: string) => {
        if (!answer) setFile(picture);
        setUnsent(null);
        if (!picture) return;
        // Sent again under its first name, so a picture that did arrive is not stored twice.
        const key = again ?? (answer ? `opt_${answer}` : `img-${Date.now().toString(36)}`);
        if (!answer && spot.current) spots.current.set(key, spot.current);
        spot.current = null;
        // A save still on its way does not know this picture and would take it off again.
        await running.current;
        let answered = false;
        pictureForm.transform(() => ({
            client_id: composer,
            post: post.current?.id,
            key,
            image: picture,
            from,
        }));
        pictureForm.post(
            '/posts/media',
            action.track('picture', {
                forceFormData: true,
                preserveState: true,
                preserveScroll: true,
                onSuccess: (page) => {
                    answered = true;
                    const next = adopted(page);
                    if (next && !post.current) keep({ id: next.id, version: next.version });
                    setFile(null);
                },
                // A refusal of the picture itself: sending it again would change nothing.
                onError: () => (answered = true),
                onFinish: () => {
                    if (!answered) setUnsent({ picture, key, answer });
                },
            }),
        );
    };

    const clear = () => {
        // What was there stays as a checkpoint of the draft.
        if (blocks.length > 0) before.current = forSave(blocks);
        setBlocks([]);
        setFingerprint(null);
        setQuestion(null);
        area.current?.focus();
    };

    const onPaste = (event: React.ClipboardEvent) => {
        if (event.clipboardData.getData('text').length >= LARGE_PASTE && plainText(blocks) !== '') {
            before.current = forSave(blocks);
        }
    };

    /** A picture taken out or moved changes what the preview showed. */
    const edit = (next: PostBlock[]) => {
        const media = (of: PostBlock[]) => String(mediaOf(of).sort((a, b) => a - b));
        if (media(next) !== media(blocks)) setFingerprint(null);
        setBlocks(next);
    };

    const leave = (to: string) => {
        leaving.current = true;
        router.visit(to);
    };

    /** Saves what is on screen, then puts the draft aside. */
    const shelve = async () => {
        await running.current;
        if (unsaved.current) await writing.current();
        if (failed.current !== null) return;
        router.put(
            `/posts/${post.current!.id}/shelf`,
            {},
            action.track('delete', { preserveState: true, onSuccess: () => leave('/posts/drafts') }),
        );
    };

    const describe = (media: number, changes: Partial<PictureBlock> | null) =>
        edit(
            mapPictures(blocks, (picture) =>
                picture.media === media ? changes && { ...picture, ...changes } : picture,
            ),
        );

    return (
        <>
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

            {conflict && <ConflictResolver conflict={conflict} busy={saving === 'saving'} onResolve={settle} />}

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
                    intro={
                        draft?.scheduleProblem && (
                            <p className="status status-warn">
                                <AppIcon name="error" />
                                {t(scheduleProblem(draft.scheduleProblem))}
                            </p>
                        )
                    }
                    onSubmit={review}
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

                    {/* Held still while two versions are being settled. */}
                    <div className="min-w-0" inert={conflict !== null} onPaste={onPaste}>
                        <BlockEditor
                            value={blocks}
                            onChange={edit}
                            max={maxChars}
                            error={errors.blocks}
                            describedBy={`${id}-count`}
                            frequent={blockUses}
                            rules={blockRules}
                            onPicture={
                                mediaOf(blocks).length < maxImages
                                    ? (at) => {
                                          spot.current = at;
                                          picker.current?.querySelector('input')?.click();
                                      }
                                    : undefined
                            }
                            inputRef={area}
                        />
                    </div>
                    {hasAddress(blocks) && (
                        <div className="flex flex-wrap gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                icon="link"
                                disabled={conflict !== null}
                                onClick={() => void dress()}
                            >
                                {t('link_card.open')}
                            </Button>
                            {withoutTracking(blocks) !== blocks && (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    onClick={() => edit(withoutTracking(blocks))}
                                >
                                    {t('link_card.strip')}
                                </Button>
                            )}
                        </div>
                    )}
                    <p id={`${id}-count`} className={over > 0 ? 'field-error' : 'muted'}>
                        {t('posts.characters', { count: length, max: maxChars })}
                    </p>
                    <ErrorText>{errors.version}</ErrorText>
                    <div className="save-state">
                        <Pending
                            busy={saving === 'saving'}
                            label={t('posts.saving')}
                            error={saving === 'failed' ? (problem ?? t('posts.save_failed')) : undefined}
                            onRetry={conflict ? undefined : retry}
                        >
                            <p role="status" className="muted label-icon">
                                {dirty ? (
                                    <>
                                        <AppIcon name="pending" />
                                        {t('posts.not_saved_yet')}
                                    </>
                                ) : savedAt ? (
                                    <>
                                        <AppIcon name="done" />
                                        <When text="posts.saved_on" at={savedAt} time />
                                    </>
                                ) : null}
                            </p>
                        </Pending>
                    </div>

                    {pictures.length > 0 && (
                        <ul className="rows" aria-label={t('posts.pictures')} inert={conflict !== null}>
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
                                        onChange={(event) => describe(picture.media, { alt: event.target.value })}
                                    />
                                    <Field
                                        label={t('posts.picture_caption', { number: index + 1 })}
                                        icon="edit"
                                        maxLength={300}
                                        value={picture.caption ?? ''}
                                        onChange={(event) => describe(picture.media, { caption: event.target.value })}
                                    />
                                    {blocks[0]?.key === picture.key && (
                                        <Checkbox
                                            label={t('posts.full_width_cover')}
                                            checked={picture.full_width ?? false}
                                            onChange={(event) =>
                                                describe(picture.media, { full_width: event.target.checked })
                                            }
                                        />
                                    )}
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="delete"
                                        onClick={() => describe(picture.media, null)}
                                    >
                                        {t('posts.picture_remove', { number: index + 1 })}
                                    </Button>
                                </li>
                            ))}
                        </ul>
                    )}
                    {pollsOf(blocks).length > 0 && (
                        <div className="form-stack" inert={conflict !== null}>
                            {pollsOf(blocks).map((poll, index) => (
                                <PollEditor
                                    key={poll.key}
                                    poll={poll}
                                    number={index + 1}
                                    onChange={(next) =>
                                        edit(blocks.map((block) => (block.key === poll.key ? next : block)))
                                    }
                                    onRemove={() => edit(blocks.filter((block) => block.key !== poll.key))}
                                    onPicture={
                                        mediaOf(blocks).length < maxImages
                                            ? (option, picture) => void upload(picture, option)
                                            : undefined
                                    }
                                />
                            ))}
                        </div>
                    )}
                    {mediaOf(blocks).length < maxImages && (
                        <div
                            ref={picker}
                            inert={conflict !== null}
                            // Chosen here, a picture goes to the end again.
                            onPointerDown={() => (spot.current = null)}
                            onKeyDown={() => (spot.current = null)}
                        >
                            <FilePicker
                                label={t('posts.add_picture')}
                                name="image"
                                accept="image/jpeg,image/png,image/webp"
                                maxBytes={8 * 1024 * 1024}
                                value={file}
                                onChange={(picture) => void upload(picture)}
                                error={errors.image}
                            />
                        </div>
                    )}
                    {action.running === 'picture' && (
                        <div>
                            <progress
                                className="progress"
                                max={100}
                                value={pictureForm.progress?.percentage ?? 0}
                                aria-label={t('posts.uploading')}
                            />
                            <Button type="button" variant="secondary" icon="clear" onClick={() => pictureForm.cancel()}>
                                {t('posts.cancel_upload')}
                            </Button>
                            <Skeleton shape="post" />
                        </div>
                    )}

                    {unsent && (
                        <Pending
                            busy={false}
                            label={t('posts.uploading')}
                            error={t('posts.upload_failed')}
                            onRetry={() => void upload(unsent.picture, unsent.answer, unsent.key)}
                        />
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
                            data-sends=""
                            variant="secondary"
                            icon="save"
                            busy={action.running === 'save'}
                            disabled={action.running !== null || conflict !== null}
                            onClick={() => void send('save')}
                        >
                            {t('posts.save_draft')}
                        </Button>
                        <Button
                            icon="send"
                            busy={action.running === 'publish'}
                            disabled={action.running !== null || conflict !== null}
                            aria-disabled={reason ? true : undefined}
                            aria-describedby={reason ? `${id}-reason` : undefined}
                        >
                            {t('posts.publish')}
                        </Button>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="calendar"
                            disabled={action.running !== null || conflict !== null}
                            aria-disabled={reason ? true : undefined}
                            aria-describedby={reason ? `${id}-reason` : undefined}
                            onClick={() => void plan()}
                        >
                            {t('schedule.open')}
                        </Button>
                        {stored && (
                            <Link href={`/posts/${stored.id}`} className={buttonClass('secondary')}>
                                <AppIcon name="friends" />
                                {t('posts.signers_and_end')}
                            </Link>
                        )}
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
                            disabled={blocks.length === 0 || conflict !== null}
                            onClick={() => setQuestion({ kind: 'clear' })}
                        >
                            {t('posts.clear')}
                        </Button>
                        {stored && (
                            <>
                                <Link href={`/posts/${stored.id}/versions`} className={buttonClass('secondary')}>
                                    <AppIcon name="history" />
                                    {t('posts.versions')}
                                </Link>
                                <Button type="button" variant="secondary" icon="saved" onClick={() => void shelve()}>
                                    {t('posts.shelve')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="delete"
                                    onClick={() => setQuestion({ kind: 'delete' })}
                                >
                                    {t('posts.delete_draft')}
                                </Button>
                            </>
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
                    post={stored?.id}
                    shownPost={shownPost}
                    media={mediaOf(blocks)}
                    onFingerprint={setFingerprint}
                    onDone={() => setDetails(false)}
                />
            </Dialog>

            <Dialog
                open={question?.kind === 'preview'}
                title={t('posts.preview_title')}
                icon="reveal"
                onClose={() => setQuestion(null)}
            >
                <PostArticle post={shownPost} linked={false} level={3} />
                <p className="label-icon">
                    <AppIcon name={postAudienceIcons[choice.audience]} />
                    {t('posts.read_by', { audience: t(`post_audience.${choice.audience}`) })}
                </p>
                <div className="flex flex-wrap justify-end gap-2">
                    <Button type="button" variant="secondary" icon="edit" onClick={() => setQuestion(null)}>
                        {t('posts.keep_editing')}
                    </Button>
                    <Button
                        type="button"
                        icon="send"
                        data-initial-focus
                        busy={action.running === 'publish'}
                        onClick={() => publish()}
                    >
                        {t('posts.publish_now')}
                    </Button>
                </div>
            </Dialog>
            {question?.kind === 'card' && <CardDialog open post={question.id} onClose={() => setQuestion(null)} />}
            {question?.kind === 'schedule' && (
                <ScheduleDialog open post={question.id} version={question.version} onClose={() => setQuestion(null)} />
            )}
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
                text={t(stored ? 'posts.clear_text_draft' : 'posts.clear_text')}
                confirmLabel={t('posts.clear')}
                icon="clear"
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
                    router.delete(`/posts/${post.current!.id}`, action.track('delete', { data: { from } }));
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
                            void send('save', {}, () => leave(to));
                        }}
                    >
                        {t('posts.save_draft')}
                    </Button>
                </div>
            </Dialog>
        </>
    );
}

Compose.layout = inApp((_, t) => ({ title: t('posts.compose_title') }));
