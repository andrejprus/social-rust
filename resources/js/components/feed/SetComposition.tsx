import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { AppIcon } from '../AppIcon';
import { Checkbox, Switch } from '../Choice';
import { Form } from '../Form';
import { IconButton } from '../IconButton';
import { Select, type Option } from '../Select';
import { Button, ErrorText } from '../ui';
import { fieldIcons, sourceIcons, valueName, type Named } from './sets';

const only = ['sources', 'criteria', 'set', 'nestable', 'errors', 'status'];
const quiet = { preserveScroll: true, preserveState: true, only };

/** What a set draws from, with each source that can be left out of sharing or taken off. */
export function SetSources({
    set,
    sources,
    authors,
    topics,
    nestable,
}: {
    set: number;
    sources: Named[];
    authors: PersonSummary[];
    topics: string[];
    nestable: { id: number; name: string }[];
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<number>();
    const form = useForm({ kind: 'author', key: '', private: false });
    const choices: Record<string, Option[]> = {
        author: authors.map((person) => ({ value: String(person.id), label: person.name, icon: 'user' })),
        topic: topics.map((topic) => ({ value: topic, label: t(`interest.${topic}` as Key), icon: 'list' })),
        set: nestable.map((other) => ({ value: String(other.id), label: other.name, icon: 'columns' })),
    };
    const offered = (choices[form.data.kind] ?? []).filter(
        (option) => !sources.some((source) => source.kind === form.data.kind && source.value === option.value),
    );

    return (
        <section className="card-body form-stack" aria-labelledby="set-sources">
            <h2 id="set-sources" className="title-card label-icon">
                <AppIcon name="rss" />
                {t('feedsets.sources')}
            </h2>
            {sources.length === 0 && <p className="muted">{t('feedsets.sources_none')}</p>}
            <ul className="form-stack">
                {sources.map((source) => {
                    const name = valueName(source, t);

                    return (
                        <li key={source.id} className="row flex-wrap">
                            <span className="label-icon min-w-0 flex-1 break-words">
                                <AppIcon name={sourceIcons[source.kind] ?? 'list'} />
                                {name}
                            </span>
                            <Switch
                                label={t('feedsets.private')}
                                aria-label={t('feedsets.private_named', { name })}
                                checked={source.private}
                                disabled={action.running === source.id}
                                onChange={(event) => {
                                    const kept = event.target.checked;
                                    router
                                        .optimistic<{ sources: Named[] }>((props) => ({
                                            sources: props.sources.map((one) =>
                                                one.id === source.id ? { ...one, private: kept } : one,
                                            ),
                                        }))
                                        .put(
                                            `/feed/sets/${set}/sources/${source.id}`,
                                            { private: kept },
                                            action.track(source.id, quiet),
                                        );
                                }}
                            />
                            <IconButton
                                icon="delete"
                                label={t('feedsets.remove_named', { name })}
                                disabled={action.running === source.id}
                                onClick={() =>
                                    router.delete(
                                        `/feed/sets/${set}/sources/${source.id}`,
                                        action.track(source.id, quiet),
                                    )
                                }
                            />
                        </li>
                    );
                })}
            </ul>
            <Form
                title={t('feedsets.source_add_title')}
                level={3}
                onSubmit={() =>
                    form.post(`/feed/sets/${set}/sources`, {
                        ...quiet,
                        onSuccess: () => form.setData('key', ''),
                    })
                }
            >
                <Select
                    label={t('feedsets.source_kind')}
                    icon="filter"
                    value={form.data.kind}
                    options={(['author', 'topic', 'set'] as const).map((kind) => ({
                        value: kind,
                        label: t(`feedsets.kind_${kind}`),
                        icon: sourceIcons[kind],
                    }))}
                    onChange={(kind) => form.setData({ ...form.data, kind, key: '' })}
                />
                {offered.length === 0 ? (
                    <p className="muted">{t('feedsets.nothing_to_add')}</p>
                ) : (
                    <Select
                        label={t('feedsets.source_choice')}
                        icon={sourceIcons[form.data.kind]}
                        value={form.data.key}
                        options={offered}
                        onChange={(key) => form.setData('key', key)}
                        error={form.errors.key}
                    />
                )}
                <Checkbox
                    label={t('feedsets.private')}
                    checked={form.data.private}
                    onChange={(event) => form.setData('private', event.target.checked)}
                />
                <ErrorText>{errors.limit}</ErrorText>
                <Button icon="create" busy={form.processing}>
                    {t('feedsets.add')}
                </Button>
            </Form>
        </section>
    );
}

/** The conditions of a set, group by group. */
export function SetCriteria({
    set,
    criteria,
    authors,
    topics,
    languages,
    groups,
}: {
    set: number;
    criteria: Named[];
    authors: PersonSummary[];
    topics: string[];
    languages: string[];
    groups: number;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<number>();
    const form = useForm({ group: '1', field: 'topic', value: '' });
    const [fields] = useState(['topic', 'author', 'language', 'format', 'link'] as const);
    const values: Record<string, string[]> = {
        topic: topics,
        author: authors.map((person) => String(person.id)),
        language: languages,
        format: ['text', 'image', 'mixed', 'poll'],
        link: ['yes', 'no'],
    };
    const options: Option[] = (values[form.data.field] ?? []).map((value) => ({
        value,
        label: valueName(
            {
                kind: form.data.field,
                value,
                name:
                    form.data.field === 'author'
                        ? (authors.find((one) => String(one.id) === value)?.name ?? null)
                        : null,
            },
            t,
        ),
        icon: fieldIcons[form.data.field],
    }));
    const used = [...new Set(criteria.map((row) => row.group))];

    return (
        <section className="card-body form-stack" aria-labelledby="set-criteria">
            <h2 id="set-criteria" className="title-card label-icon">
                <AppIcon name="filter" />
                {t('feedsets.criteria')}
            </h2>
            <p className="muted">{t(criteria.length === 0 ? 'feedsets.criteria_none' : 'feedsets.criteria_hint')}</p>
            {used.map((group, index) => (
                <div key={group} className="form-stack">
                    {index > 0 && <p className="muted">{t('feedsets.or')}</p>}
                    <h3 className="font-semibold">{t('feedsets.group_number', { number: group })}</h3>
                    <ul className="form-stack">
                        {criteria
                            .filter((row) => row.group === group)
                            .map((row) => {
                                const name = t('feedsets.condition', {
                                    field: t(`feedsets.field_${row.kind as (typeof fields)[number]}`),
                                    value: valueName(row, t),
                                });

                                return (
                                    <li key={row.id} className="row">
                                        <span className="label-icon min-w-0 flex-1 break-words">
                                            <AppIcon name={fieldIcons[row.kind] ?? 'filter'} />
                                            {name}
                                        </span>
                                        <IconButton
                                            icon="delete"
                                            label={t('feedsets.remove_named', { name })}
                                            disabled={action.running === row.id}
                                            onClick={() =>
                                                router.delete(
                                                    `/feed/sets/${set}/criteria/${row.id}`,
                                                    action.track(row.id, quiet),
                                                )
                                            }
                                        />
                                    </li>
                                );
                            })}
                    </ul>
                </div>
            ))}
            <Form
                title={t('feedsets.criterion_add_title')}
                level={3}
                onSubmit={() => {
                    form.transform((data) => ({ ...data, group: Number(data.group) }));
                    form.post(`/feed/sets/${set}/criteria`, {
                        ...quiet,
                        onSuccess: () => form.setData('value', ''),
                    });
                }}
            >
                <Select
                    label={t('feedsets.group')}
                    icon="list-numbers"
                    value={form.data.group}
                    options={Array.from({ length: groups }, (_, index) => ({
                        value: String(index + 1),
                        label: t('feedsets.group_number', { number: index + 1 }),
                        icon: 'list-numbers' as const,
                    }))}
                    onChange={(group) => form.setData('group', group)}
                />
                <Select
                    label={t('feedsets.field')}
                    icon="filter"
                    value={form.data.field}
                    options={fields.map((field) => ({
                        value: field,
                        label: t(`feedsets.field_${field}`),
                        icon: fieldIcons[field],
                    }))}
                    onChange={(field) => form.setData({ ...form.data, field, value: '' })}
                />
                <Select
                    label={t('feedsets.value')}
                    icon={fieldIcons[form.data.field]}
                    value={form.data.value}
                    options={options}
                    onChange={(value) => form.setData('value', value)}
                    error={form.errors.value}
                />
                <ErrorText>{errors.limit}</ErrorText>
                <Button icon="create" busy={form.processing}>
                    {t('feedsets.add')}
                </Button>
            </Form>
        </section>
    );
}
