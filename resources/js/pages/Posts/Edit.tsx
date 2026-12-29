import { Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox, RadioGroup, Switch } from '../../components/Choice';
import { Form } from '../../components/Form';
import { PostText } from '../../components/posts/PostText';
import { alignParagraphs, paragraphs, postLength, type Paragraph } from '../../components/posts/text';
import type { PictureBlock, PostView } from '../../components/posts/types';
import { Select } from '../../components/Select';
import { Button, buttonClass, ErrorText, Field } from '../../components/ui';
import AppLayout from '../../layouts/AppLayout';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { blocksOf } from './Compose';

/** Corrections of a published post: its address, date and readers stay as they are. */
export default function Edit({
    post,
    version: current,
    topics,
    languages,
    maxChars,
    maxNote,
}: {
    post: PostView;
    version: number;
    topics: string[];
    languages: string[];
    maxChars: number;
    maxNote: number;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'save'>();
    // The version the text on screen was written from. A refused save reloads the page's data
    // with somebody else's newer one, and sending that would overwrite their correction.
    const [version] = useState(current);
    const textarea = useRef<HTMLTextAreaElement>(null);
    const original = useRef<Paragraph[]>(
        post.blocks.flatMap((block) => (block.type === 'paragraph' ? [{ key: block.key, text: block.text }] : [])),
    );
    const [text, setText] = useState(() => original.current.map((block) => block.text).join('\n\n'));
    const [pictures, setPictures] = useState(() =>
        post.blocks.filter((block): block is PictureBlock => block.type === 'image'),
    );
    const [language, setLanguage] = useState(post.language);
    const [chosen, setChosen] = useState(post.topics);
    const [note, setNote] = useState('');
    const [kind, setKind] = useState('minor');
    const [open, setOpen] = useState(post.historyPublic);
    const length = postLength(text);

    const describe = (index: number, changes: Partial<PictureBlock>) =>
        setPictures(pictures.map((picture, at) => (at === index ? { ...picture, ...changes } : picture)));

    const save = () =>
        router.put(
            `/posts/${post.id}/content`,
            {
                version,
                blocks: blocksOf(alignParagraphs(paragraphs(text), original.current), pictures),
                language,
                topics: chosen,
                note,
                major: kind === 'major',
                history_public: open,
            },
            action.track('save', { preserveScroll: true }),
        );

    return (
        <AppLayout title={t('posts.correct_title')}>
            <section className="card-body form-stack">
                <Form
                    title={t('posts.correct_title')}
                    icon="edit"
                    level={1}
                    intro={<p className="muted">{t('posts.correct_text')}</p>}
                    onSubmit={save}
                >
                    <PostText
                        value={text}
                        onChange={setText}
                        max={maxChars}
                        error={errors.blocks}
                        inputRef={textarea}
                    />
                    <p className={length > maxChars ? 'field-error' : 'muted'}>
                        {t('posts.characters', { count: length, max: maxChars })}
                    </p>
                    <ErrorText>{errors.version}</ErrorText>
                    {version !== current && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            onClick={() => router.get(`/posts/${post.id}/edit`)}
                        >
                            {t('posts.load_current')}
                        </Button>
                    )}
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
                                        onClick={() => setPictures(pictures.filter((it) => it.media !== picture.media))}
                                    >
                                        {t('posts.picture_remove', { number: index + 1 })}
                                    </Button>
                                </li>
                            ))}
                        </ul>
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
                    <RadioGroup
                        label={t('posts.edit_kind')}
                        name="kind"
                        value={kind}
                        options={[
                            { value: 'minor', label: t('posts.edit_kind_minor'), icon: 'edit' },
                            { value: 'major', label: t('posts.edit_kind_major'), icon: 'error' },
                        ]}
                        onChange={setKind}
                    />
                    <Field
                        label={t('posts.edit_note')}
                        icon="about"
                        maxLength={maxNote}
                        value={note}
                        onChange={(event) => setNote(event.target.value)}
                    />
                    <Switch
                        label={t('posts.history_public')}
                        icon="history"
                        checked={open}
                        onChange={(event) => setOpen(event.target.checked)}
                    />
                    <div className="flex flex-wrap gap-2">
                        <Button icon="save" busy={action.running === 'save'}>
                            {t('posts.save_changes')}
                        </Button>
                        <Link href={`/posts/${post.id}`} className={buttonClass('secondary')}>
                            <AppIcon name="back" />
                            {t('posts.close')}
                        </Link>
                    </div>
                </Form>
            </section>
        </AppLayout>
    );
}
