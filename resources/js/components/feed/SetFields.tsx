import { useForm } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import { Switch } from '../Choice';
import { FormCard } from '../Form';
import { Select } from '../Select';
import { Button, ErrorText, Field, TextArea } from '../ui';
import { coverOptions, type Cover } from './sets';

export interface SetValues {
    name: string;
    description: string;
    cover: Cover;
    match_all: boolean;
    window_days: string;
    follow_updates: boolean;
    inherit_criteria: boolean;
}

export const newSet: SetValues = {
    name: '',
    description: '',
    cover: 'general',
    match_all: false,
    window_days: '0',
    follow_updates: false,
    inherit_criteria: true,
};

/** A new set, or the name and period of one's own. */
export function SetFields({
    title,
    url,
    method,
    initial,
    covers,
    windows,
    copied = false,
}: {
    title: string;
    url: string;
    method: 'post' | 'put';
    initial: SetValues;
    covers: Cover[];
    windows: number[];
    /** Copied from somebody: what is taken over from there can be chosen. */
    copied?: boolean;
}) {
    const t = useT();
    const form = useForm<SetValues>(initial);
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <FormCard
            title={title}
            onSubmit={() => {
                form.transform((data) => ({ ...data, window_days: Number(data.window_days) }));
                form[method](url, { preserveScroll: true });
            }}
        >
            <Field
                label={t('feedsets.name')}
                name="name"
                icon="edit"
                autoComplete="off"
                maxLength={60}
                value={form.data.name}
                onChange={(event) => form.setData('name', event.target.value)}
                error={errors.name}
            />
            <TextArea
                label={t('feedsets.description')}
                name="description"
                icon="about"
                maxLength={300}
                value={form.data.description}
                onChange={(event) => form.setData('description', event.target.value)}
                error={errors.description}
            />
            <Select
                label={t('feedsets.cover')}
                icon="photo"
                value={form.data.cover}
                options={coverOptions(covers, t)}
                onChange={(cover) => form.setData('cover', cover as Cover)}
                error={errors.cover}
            />
            <Select
                label={t('feedsets.window')}
                icon="calendar"
                value={form.data.window_days}
                options={windows.map((days) => ({
                    value: String(days),
                    label: t(`feedsets.window_${days as 0 | 1 | 7 | 30 | 90}`),
                    icon: days === 0 ? 'done' : 'clock',
                }))}
                onChange={(days) => form.setData('window_days', days)}
                error={errors.window_days}
            />
            <Switch
                label={t('feedsets.match_all')}
                checked={form.data.match_all}
                onChange={(event) => form.setData('match_all', event.target.checked)}
            />
            {copied && (
                <>
                    <Switch
                        label={t('feedsets.follow_updates')}
                        checked={form.data.follow_updates}
                        onChange={(event) => form.setData('follow_updates', event.target.checked)}
                    />
                    <Switch
                        label={t('feedsets.inherit_criteria')}
                        checked={form.data.inherit_criteria}
                        onChange={(event) => form.setData('inherit_criteria', event.target.checked)}
                    />
                </>
            )}
            <ErrorText>{errors.limit}</ErrorText>
            <Button icon={method === 'post' ? 'create' : 'save'} busy={form.processing}>
                {t(method === 'post' ? 'feedsets.create' : 'common.save')}
            </Button>
        </FormCard>
    );
}
