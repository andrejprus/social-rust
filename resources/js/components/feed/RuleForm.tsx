import { useForm } from '@inertiajs/react';
import { useState } from 'react';

import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import type { PersonSummary } from '../../types';
import { AppIcon } from '../AppIcon';
import { Checkbox, Switch } from '../Choice';
import { DatePicker } from '../DatePicker';
import { FormCard } from '../Form';
import { Skeleton } from '../Loading';
import { Select } from '../Select';
import { ErrorState } from '../States';
import { Button, ErrorText, Field, TextArea } from '../ui';
import { ruleData, ruleIcons, type Rule, type RuleKind } from './rules';
import { tabIcons, type FeedTab } from './types';

interface Trial {
    checked: number;
    count: number;
    samples: {
        id: string;
        author: PersonSummary;
        excerpt: string;
        fragment: { before: string; found: string; after: string };
    }[];
}

type Tried = { state: 'loading' | 'failed' } | { state: 'done'; trial: Trial } | null;

const blank = {
    kind: 'word' as RuleKind,
    value: '',
    action: 'hide' as Rule['action'],
    field: 'body' as Rule['field'],
    case_sensitive: false,
    whole_word: true,
    include_quotes: false,
    except_author: null as number | null,
    until: '',
    paused_tabs: [] as FeedTab[],
    enabled: true,
};

/** Adds a rule or changes one, and says beforehand what it would keep out. */
export function RuleForm({
    rule,
    authors,
    tabs,
    gallerySizes,
    today,
    onDone,
}: {
    /** The rule being changed; none where one is added. */
    rule: Rule | null;
    authors: PersonSummary[];
    tabs: FeedTab[];
    gallerySizes: number[];
    today: string;
    onDone: () => void;
}) {
    const t = useT();
    const form = useForm(rule ? ruleData(rule) : blank);
    const [tried, setTried] = useState<Tried>(null);
    const { data } = form;
    const word = data.kind === 'word';

    const kind = (next: RuleKind) => {
        form.setData((held) => ({
            ...held,
            kind: next,
            value: next === 'gallery' ? String(gallerySizes[0]) : '',
        }));
        setTried(null);
    };
    const save = () => {
        const options = {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setTried(null);
                onDone();
            },
        };
        if (rule) form.put(`/feed/rules/${rule.id}`, options);
        else form.post('/feed/rules', options);
    };
    const trial = () => {
        setTried({ state: 'loading' });
        form.clearErrors();
        sendJson<Trial & { errors?: Record<string, string | string[]> }>('POST', '/feed/rules/preview', {
            ...data,
            changed: rule?.id,
        })
            .then(({ status, data: answer }) => {
                if (status === 200 && answer) return setTried({ state: 'done', trial: answer });
                if (status !== 422 || !answer?.errors) return setTried({ state: 'failed' });
                setTried(null);
                for (const [field, message] of Object.entries(answer.errors)) {
                    form.setError(field as keyof typeof blank, Array.isArray(message) ? message[0] : message);
                }
            })
            .catch(() => setTried({ state: 'failed' }));
    };

    return (
        <FormCard title={t(rule ? 'feed.rule_edit' : 'feed.rule_add')} icon={rule ? 'edit' : 'create'} onSubmit={save}>
            <Select
                label={t('feed.rule_kind')}
                name="kind"
                icon="filter"
                value={data.kind}
                options={(Object.keys(ruleIcons) as RuleKind[]).map((value) => ({
                    value,
                    label: t(`feed.rule_kind_${value}`),
                    icon: ruleIcons[value],
                }))}
                onChange={(value) => kind(value as RuleKind)}
                error={form.errors.kind}
            />
            <Select
                label={t('feed.rule_action')}
                name="action"
                icon="list-check"
                value={data.action}
                options={[
                    { value: 'hide', label: t('feed.rule_action_hide'), icon: 'hide' },
                    { value: 'keep', label: t('feed.rule_action_keep'), icon: 'reveal' },
                ]}
                onChange={(value) => form.setData('action', value as Rule['action'])}
                error={form.errors.action}
            />
            {word && (
                <>
                    <TextArea
                        label={t('feed.rule_words')}
                        name="value"
                        icon="quote"
                        value={data.value}
                        onChange={(event) => form.setData('value', event.target.value)}
                        error={form.errors.value}
                    />
                    <Select
                        label={t('feed.rule_field')}
                        name="field"
                        icon="search"
                        value={data.field}
                        options={[
                            { value: 'body', label: t('feed.rule_field_body'), icon: 'posts' },
                            { value: 'title', label: t('feed.rule_field_title'), icon: 'heading' },
                        ]}
                        onChange={(value) => form.setData('field', value as Rule['field'])}
                        error={form.errors.field}
                    />
                    <Checkbox
                        label={t('feed.rule_case')}
                        name="case_sensitive"
                        checked={data.case_sensitive}
                        onChange={(event) => form.setData('case_sensitive', event.target.checked)}
                    />
                    <Checkbox
                        label={t('feed.rule_whole')}
                        name="whole_word"
                        checked={data.whole_word}
                        onChange={(event) => form.setData('whole_word', event.target.checked)}
                    />
                    {data.field === 'body' && (
                        <Checkbox
                            label={t('feed.rule_quotes')}
                            name="include_quotes"
                            checked={data.include_quotes}
                            onChange={(event) => form.setData('include_quotes', event.target.checked)}
                        />
                    )}
                </>
            )}
            {data.kind === 'gallery' && (
                <Select
                    label={t('feed.rule_gallery')}
                    name="value"
                    icon="album"
                    value={data.value}
                    options={gallerySizes.map((size) => ({
                        value: String(size),
                        label: t('feed.rule_more_pictures', { count: size }),
                        icon: 'album',
                    }))}
                    onChange={(value) => form.setData('value', value)}
                    error={form.errors.value}
                />
            )}
            {data.kind === 'domain' && (
                <Field
                    label={t('feed.rule_domain')}
                    name="value"
                    icon="link"
                    inputMode="url"
                    value={data.value}
                    onChange={(event) => form.setData('value', event.target.value)}
                    error={form.errors.value}
                />
            )}
            {data.kind === 'attachments' && <p className="muted">{t('feed.rule_attachments_hint')}</p>}
            <Select
                label={t('feed.rule_except')}
                name="except_author"
                icon="star"
                value={data.except_author === null ? '' : String(data.except_author)}
                options={[
                    { value: '', label: t('feed.rule_except_none'), icon: 'clear' },
                    ...authors.map((author) => ({
                        value: String(author.id),
                        label: author.name,
                        icon: 'user' as const,
                    })),
                    // Spared earlier and not followed any more.
                    ...(rule?.exceptAuthor && !authors.some((author) => author.id === rule.exceptAuthor)
                        ? [
                              {
                                  value: String(rule.exceptAuthor),
                                  label: t('feed.rule_except_gone'),
                                  icon: 'lock' as const,
                              },
                          ]
                        : []),
                ]}
                onChange={(value) => form.setData('except_author', value === '' ? null : Number(value))}
                error={form.errors.except_author}
            />
            <DatePicker
                label={t('feed.rule_until')}
                name="until"
                icon="calendar"
                value={data.until}
                min={today}
                max="2100-12-31"
                onChange={(until) => form.setData('until', until)}
                error={form.errors.until}
            />
            <fieldset>
                <legend className="label">{t('feed.rule_paused_in')}</legend>
                {tabs.map((tab) => (
                    <Checkbox
                        key={tab}
                        label={t(`feed.tab_${tab}`)}
                        icon={tabIcons[tab]}
                        checked={data.paused_tabs.includes(tab)}
                        onChange={(event) =>
                            form.setData(
                                'paused_tabs',
                                event.target.checked
                                    ? [...data.paused_tabs, tab]
                                    : data.paused_tabs.filter((other) => other !== tab),
                            )
                        }
                    />
                ))}
                <ErrorText>{form.errors.paused_tabs}</ErrorText>
            </fieldset>
            <Switch
                label={t('feed.rule_enabled')}
                name="enabled"
                checked={data.enabled}
                onChange={(event) => form.setData('enabled', event.target.checked)}
            />
            <div className="flex flex-wrap gap-2">
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
                <Button type="button" variant="secondary" icon="play" busy={tried?.state === 'loading'} onClick={trial}>
                    {t('feed.rule_try')}
                </Button>
                {rule && (
                    <Button type="button" variant="secondary" icon="clear" onClick={onDone}>
                        {t('common.cancel')}
                    </Button>
                )}
            </div>
            {tried?.state === 'loading' && <Skeleton shape="list" />}
            {tried?.state === 'failed' && <ErrorState text={t('feed.rule_try_failed')} onRetry={trial} />}
            {tried?.state === 'done' && <TrialResult trial={tried.trial} />}
        </FormCard>
    );
}

function TrialResult({ trial }: { trial: Trial }) {
    const t = useT();

    return (
        <div className="form-stack" role="status">
            <p className="label-icon">
                <AppIcon name="list-check" />
                {t('feed.rule_tried', { count: trial.count, checked: trial.checked })}
            </p>
            <ul className="form-stack">
                {trial.samples.map((sample) => (
                    <li key={sample.id} className="row flex-wrap">
                        <div className="min-w-0 flex-1">
                            <p className="font-semibold break-words">{sample.author.name}</p>
                            <p className="break-words">
                                {sample.fragment.before}
                                <mark>{sample.fragment.found}</mark>
                                {sample.fragment.after}
                            </p>
                            {sample.fragment.before === '' && sample.fragment.after === '' && (
                                <p className="muted break-words">{sample.excerpt}</p>
                            )}
                        </div>
                    </li>
                ))}
            </ul>
        </div>
    );
}
