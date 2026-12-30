import { Link, router, usePage } from '@inertiajs/react';
import { useRef, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox, RadioGroup, Switch } from '../../components/Choice';
import { Form } from '../../components/Form';
import { blocksLength, forSave, mapPictures, picturesOf, pollsOf } from '../../components/posts/blocks';
import { CardDialog } from '../../components/posts/CardDialog';
import { hasAddress, withoutTracking } from '../../components/posts/links';
import { PollEditor } from '../../components/posts/PollEditor';
import { BlockEditor } from '../../components/posts/editor/BlockEditor';
import type { BlockRules } from '../../components/posts/editor/palette';
import type { PictureBlock, PostBlock, PostView } from '../../components/posts/types';
import { Select } from '../../components/Select';
import { Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';

/** Corrections of a published post: its address, date and readers stay as they are. */
export default function Edit({
    post,
    version: current,
    topics,
    languages,
    maxChars,
    maxNote,
    blockUses,
    blockRules,
}: {
    post: PostView;
    version: number;
    topics: string[];
    languages: string[];
    maxChars: number;
    maxNote: number;
    blockUses?: string[];
    blockRules?: BlockRules;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'save' | 'reload'>();
    // The version the text on screen was written from. A refused save reloads the page's data
    // with somebody else's newer one, and sending that would overwrite their correction.
    const [version] = useState(current);
    const area = useRef<HTMLElement>(null);
    const [blocks, setBlocks] = useState(post.blocks);
    const [dressing, setDressing] = useState(false);
    const pictures = picturesOf(blocks);
    const [language, setLanguage] = useState(post.language);
    const [chosen, setChosen] = useState(post.topics);
    const [note, setNote] = useState('');
    const [kind, setKind] = useState('minor');
    const [open, setOpen] = useState(post.historyPublic);
    const length = blocksLength(blocks);

    const describe = (media: number, changes: Partial<PictureBlock> | null) =>
        setBlocks(
            mapPictures(blocks, (picture) =>
                picture.media === media ? changes && { ...picture, ...changes } : picture,
            ),
        );

    const save = () =>
        router.put(
            `/posts/${post.id}/content`,
            {
                version,
                blocks: forSave(blocks),
                language,
                topics: chosen,
                note,
                major: kind === 'major',
                history_public: open,
            },
            action.track('save', { preserveScroll: true }),
        );

    return (
        <>
            <section className="card-body form-stack">
                <Form
                    title={t('posts.correct_title')}
                    icon="edit"
                    level={1}
                    intro={<p className="muted">{t('posts.correct_text')}</p>}
                    onSubmit={save}
                >
                    <BlockEditor
                        value={blocks}
                        onChange={(next: PostBlock[]) => setBlocks(next)}
                        max={maxChars}
                        error={errors.blocks}
                        frequent={blockUses}
                        rules={blockRules}
                        inputRef={area}
                    />
                    {(hasAddress(blocks) || post.linkCard) && (
                        <div className="flex flex-wrap gap-2">
                            <Button type="button" variant="secondary" icon="link" onClick={() => setDressing(true)}>
                                {t('link_card.open')}
                            </Button>
                            {withoutTracking(blocks) !== blocks && (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    onClick={() => setBlocks(withoutTracking(blocks))}
                                >
                                    {t('link_card.strip')}
                                </Button>
                            )}
                        </div>
                    )}
                    <p className={length > maxChars ? 'field-error' : 'muted'}>
                        {t('posts.characters', { count: length, max: maxChars })}
                    </p>
                    <ErrorText>{errors.version}</ErrorText>
                    {version !== current && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            busy={action.running === 'reload'}
                            onClick={() => router.get(`/posts/${post.id}/edit`, {}, action.track('reload'))}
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
                    {pollsOf(blocks).map((poll, index) => (
                        <PollEditor
                            key={poll.key}
                            poll={poll}
                            number={index + 1}
                            onChange={(next) =>
                                setBlocks(blocks.map((block) => (block.key === poll.key ? next : block)))
                            }
                            onRemove={() => setBlocks(blocks.filter((block) => block.key !== poll.key))}
                        />
                    ))}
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
                <CardDialog open={dressing} post={post.id} onClose={() => setDressing(false)} />
            </section>
        </>
    );
}

Edit.layout = inApp((_, t) => ({ title: t('posts.correct_title') }));
