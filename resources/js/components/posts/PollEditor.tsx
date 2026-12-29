import { useId, useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon, type IconName } from '../AppIcon';
import { Switch } from '../Choice';
import { FilePicker } from '../FilePicker';
import { Select } from '../Select';
import { SortableList } from '../SortableList';
import { Button, ErrorText, Field } from '../ui';
import { freshKey } from './blocks';
import { durations, MAX_OPTIONS, repeated } from './poll';
import type { PollBlock, PollChoice, PollMode } from './types';

const modes: { value: PollMode; icon: IconName }[] = [
    { value: 'single', icon: 'done' },
    { value: 'multiple', icon: 'list-check' },
    { value: 'ranked', icon: 'list-numbers' },
    { value: 'scale', icon: 'polls' },
];

/** These fields stand inside the composer's form; Enter must not publish. */
const stay = (event: React.KeyboardEvent) => {
    if (event.key === 'Enter') event.preventDefault();
};

const digits = (value: string) => Number(value.replace(/\D/g, '')) || null;

/** The settings of one poll, in a card of its own under the text. */
export function PollEditor({
    poll,
    number,
    onChange,
    onRemove,
    onPicture,
}: {
    poll: PollBlock;
    number: number;
    onChange: (poll: PollBlock) => void;
    onRemove: () => void;
    /** Takes a picture for an answer; corrections of a published post take none. */
    onPicture?: (option: string, picture: File) => void;
}) {
    const t = useT();
    const id = useId();
    const [adding, setAdding] = useState<string | null>(null);
    const set = (changes: Partial<PollBlock>) => onChange({ ...poll, ...changes });
    const describe = (key: string, changes: Partial<PollChoice>) =>
        set({ options: poll.options.map((option) => (option.key === key ? { ...option, ...changes } : option)) });
    const merged = repeated(poll.options);
    const counted = poll.mode === 'multiple' || poll.mode === 'ranked';
    const steps = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, at) => from + at);
    const low = poll.scale_min ?? 1;
    const high = poll.scale_max ?? 5;

    return (
        <section className="poll-editor" aria-labelledby={id}>
            <h3 id={id} className="title-card label-icon">
                <AppIcon name="polls" />
                {t('poll.editor_title', { number })}
            </h3>
            <Field
                label={t('poll.question')}
                icon="help"
                maxLength={200}
                value={poll.question}
                onKeyDown={stay}
                onChange={(event) => set({ question: event.target.value })}
            />
            <Field
                label={t('poll.hint')}
                icon="about"
                maxLength={200}
                value={poll.hint ?? ''}
                onKeyDown={stay}
                onChange={(event) => set({ hint: event.target.value })}
            />
            <Select
                label={t('poll.mode')}
                icon="polls"
                value={poll.mode}
                options={modes.map(({ value, icon }) => ({ value, label: t(`poll.mode_${value}`), icon }))}
                onChange={(mode) => set({ mode: mode as PollMode, max_choices: null })}
            />
            {counted && (
                <Select
                    label={t('poll.max_choices')}
                    icon="list-numbers"
                    value={String(poll.max_choices ?? '')}
                    options={[
                        { value: '', label: t('poll.max_all'), icon: 'list-check' as IconName },
                        ...steps(2, Math.max(2, poll.options.length)).map((count) => ({
                            value: String(count),
                            label: t('poll.max_count', { count }),
                            icon: 'list-numbers' as IconName,
                        })),
                    ]}
                    onChange={(value) => set({ max_choices: value ? Number(value) : null })}
                />
            )}
            {poll.mode === 'scale' && (
                <div className="grid gap-2 sm:grid-cols-2">
                    <Select
                        label={t('poll.scale_min')}
                        icon="list-numbers"
                        value={String(low)}
                        options={steps(0, 9).map((step) => ({
                            value: String(step),
                            label: String(step),
                            icon: 'list-numbers',
                        }))}
                        onChange={(value) =>
                            set({
                                scale_min: Number(value),
                                scale_max: Math.min(Math.max(high, Number(value) + 1), Number(value) + 9),
                            })
                        }
                    />
                    <Select
                        label={t('poll.scale_max')}
                        icon="list-numbers"
                        value={String(high)}
                        options={steps(low + 1, low + 9).map((step) => ({
                            value: String(step),
                            label: String(step),
                            icon: 'list-numbers',
                        }))}
                        onChange={(value) => set({ scale_max: Number(value) })}
                    />
                </div>
            )}

            <SortableList
                label={t('poll.options')}
                items={poll.options}
                keyOf={(option) => option.key}
                nameOf={(option, index) => option.label || t('poll.option', { number: index + 1 })}
                onReorder={(options) => set({ options })}
            >
                {(option, index) => (
                    <div className="form-stack">
                        <Field
                            label={t('poll.option', { number: index + 1 })}
                            icon="edit"
                            maxLength={100}
                            value={option.label}
                            onKeyDown={stay}
                            onChange={(event) => describe(option.key, { label: event.target.value })}
                        />
                        {merged.has(option.key) && <p className="muted">{t('poll.will_merge')}</p>}
                        {option.media ? (
                            <div className="flex flex-wrap items-end gap-2">
                                {option.url && <img src={option.url} alt="" className="poll-picture" />}
                                <div className="min-w-0 flex-1 basis-40">
                                    <Field
                                        label={t('poll.option_alt', { number: index + 1 })}
                                        icon="about"
                                        maxLength={300}
                                        value={option.alt ?? ''}
                                        onKeyDown={stay}
                                        onChange={(event) => describe(option.key, { alt: event.target.value })}
                                    />
                                </div>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="delete"
                                    onClick={() =>
                                        describe(option.key, { media: null, url: undefined, alt: undefined })
                                    }
                                >
                                    {t('poll.remove_picture', { number: index + 1 })}
                                </Button>
                            </div>
                        ) : (
                            onPicture &&
                            (adding === option.key ? (
                                <FilePicker
                                    label={t('poll.option_picture', { number: index + 1 })}
                                    accept="image/jpeg,image/png,image/webp"
                                    maxBytes={8 * 1024 * 1024}
                                    value={null}
                                    onChange={(file) => {
                                        if (!file) return;
                                        setAdding(null);
                                        onPicture(option.key, file);
                                    }}
                                />
                            ) : (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="photo"
                                    onClick={() => setAdding(option.key)}
                                >
                                    {t('poll.add_picture', { number: index + 1 })}
                                </Button>
                            ))
                        )}
                        <Button
                            type="button"
                            variant="secondary"
                            icon="delete"
                            onClick={() => set({ options: poll.options.filter((it) => it.key !== option.key) })}
                        >
                            {t('poll.remove_option', { number: index + 1 })}
                        </Button>
                    </div>
                )}
            </SortableList>
            {poll.options.length < MAX_OPTIONS && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="create"
                    onClick={() => set({ options: [...poll.options, { key: freshKey(), label: '' }] })}
                >
                    {t('poll.add_option')}
                </Button>
            )}

            <Select
                label={t('poll.closes')}
                icon="pending"
                value={String(poll.closes_in_hours ?? '')}
                options={[
                    { value: '', label: t('poll.closes_never'), icon: 'everyone' as IconName },
                    ...durations.map((hours) => ({
                        value: String(hours),
                        label:
                            hours < 24
                                ? t('poll.closes_hours', { count: hours })
                                : t('poll.closes_days', { count: hours / 24 }),
                        icon: 'pending' as IconName,
                    })),
                ]}
                onChange={(value) =>
                    set({
                        closes_in_hours: value ? Number(value) : null,
                        hide_until_closed: value ? poll.hide_until_closed : false,
                    })
                }
            />
            <Switch
                label={t('poll.hide_until_closed')}
                icon="lock"
                checked={poll.hide_until_closed ?? false}
                disabled={!poll.closes_in_hours}
                onChange={(event) => set({ hide_until_closed: event.target.checked })}
            />
            <Switch
                label={t('poll.allow_additions')}
                icon="create"
                checked={poll.allow_additions ?? false}
                onChange={(event) => set({ allow_additions: event.target.checked })}
            />
            <Field
                label={t('poll.quorum')}
                icon="friends"
                inputMode="numeric"
                maxLength={5}
                value={poll.quorum ? String(poll.quorum) : ''}
                onKeyDown={stay}
                onChange={(event) => set({ quorum: digits(event.target.value) })}
            />
            <ErrorText>{merged.size > 0 ? t('poll.merge_note') : undefined}</ErrorText>
            <Button type="button" variant="secondary" icon="delete" onClick={onRemove}>
                {t('poll.remove', { number })}
            </Button>
        </section>
    );
}
