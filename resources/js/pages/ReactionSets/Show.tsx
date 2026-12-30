import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { DatePicker } from '../../components/DatePicker';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { ReactionSetPreview } from '../../components/reactions/ReactionSetPreview';
import { SetFields } from '../../components/reactions/SetFields';
import { SetSigns, type Item } from '../../components/reactions/SetSigns';
import type { SetCard } from '../../components/reactions/sets';
import { Select } from '../../components/Select';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { addDays, today } from '../../lib/date';
import { useT, type Key } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';

interface Given {
    id: number;
    version: number;
    postType: string;
    section: string;
    from: string;
    until: string | null;
}

interface Props {
    set: SetCard;
    items: Item[];
    versions: { id: number; version: number; published: boolean }[];
    assignments: Given[];
    older: { posts: { id: string; excerpt: string; kind: string; version: number }[]; total: number };
    topics: string[];
    kinds: string[];
    limits: { items: number; quick: number };
}

export default function ReactionSetPage({ set, items, versions, assignments, older, topics, kinds, limits }: Props) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'publish' | 'version' | 'close' | `end-${number}`>();
    const [closing, setClosing] = useState(false);
    const active = items.filter((item) => !item.retired);
    const quiet = { preserveScroll: true };

    return (
        <>
            <h1 className="title-page break-words">{set.name}</h1>
            <div className="flex flex-wrap items-center gap-2">
                <span className={`status ${set.published ? 'status-ok' : 'status-warn'}`}>
                    {t(set.published ? 'reaction_sets.state_published' : 'reaction_sets.state_draft', {
                        version: set.version,
                    })}
                </span>
                {set.closed && <span className="status status-quiet">{t('reaction_sets.state_closed')}</span>}
                <Link href="/reaction-sets" className={buttonClass('link')}>
                    {t('reaction_sets.back')}
                </Link>
            </div>
            <p className="muted">{t(set.published ? 'reaction_sets.published_note' : 'reaction_sets.draft_note')}</p>
            {versions.length > 1 && (
                <nav aria-label={t('reaction_sets.versions')} className="flex flex-wrap gap-2">
                    {versions.map((version) => (
                        <Link
                            key={version.id}
                            href={`/reaction-sets/${version.id}`}
                            className="status status-quiet link"
                            aria-current={version.id === set.id ? 'page' : undefined}
                        >
                            {t(version.published ? 'reaction_sets.state_published' : 'reaction_sets.state_draft', {
                                version: version.version,
                            })}
                        </Link>
                    ))}
                </nav>
            )}

            {!set.published && <Details key={set.id} set={set} items={active} topics={topics} kinds={kinds} />}
            <SetSigns set={set} items={items} limits={limits} errors={errors} />
            <ReactionSetPreview signs={active} most={limits.items} />

            {/* What stops publishing is said beside the button that asks. */}
            <ErrorText>{errors.set ?? errors.neutral}</ErrorText>
            <div className="flex flex-wrap gap-2">
                {set.published ? (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="duplicate"
                        busy={action.running === 'version'}
                        onClick={() => router.post(`/reaction-sets/${set.id}/versions`, {}, action.track('version'))}
                    >
                        {t('reaction_sets.new_version')}
                    </Button>
                ) : (
                    <Button
                        type="button"
                        icon="send"
                        busy={action.running === 'publish'}
                        onClick={() =>
                            router.post(`/reaction-sets/${set.id}/publication`, {}, action.track('publish', quiet))
                        }
                    >
                        {t('reaction_sets.publish')}
                    </Button>
                )}
                {!set.closed && (
                    <Button type="button" variant="secondary" icon="lock" onClick={() => setClosing(true)}>
                        {t('reaction_sets.close')}
                    </Button>
                )}
            </div>
            <ConfirmDialog
                open={closing}
                title={t('reaction_sets.close_title')}
                text={t('reaction_sets.close_text')}
                confirmLabel={t('reaction_sets.close')}
                icon="lock"
                busy={action.running === 'close'}
                onConfirm={() =>
                    router.post(
                        `/reaction-sets/${set.id}/closure`,
                        {},
                        action.track('close', { ...quiet, onSuccess: () => setClosing(false) }),
                    )
                }
                onClose={() => setClosing(false)}
            />

            {set.published && <Assign key={set.id} set={set} />}
            {assignments.length > 0 && (
                <section className="card-body" aria-labelledby="set-given">
                    <h2 id="set-given" className="title-card label-icon">
                        <AppIcon name="calendar" />
                        {t('reaction_sets.given')}
                    </h2>
                    <ul className="rows">
                        {assignments.map((row) => (
                            <li key={row.id} className="flex flex-wrap items-center gap-2 py-2">
                                <span className="min-w-0 flex-1">
                                    {t(`reaction_sets.kind_${row.postType}` as Key)}
                                    {', '}
                                    {row.section ? t(`interest.${row.section}` as Key) : t('reaction_sets.any_section')}
                                    {', '}
                                    {row.until
                                        ? t('reaction_sets.during', { from: row.from, until: row.until })
                                        : t('reaction_sets.from_day', { from: row.from })}
                                </span>
                                <span className="status status-quiet">
                                    {t('reaction_sets.version', { version: row.version })}
                                </span>
                                <Button
                                    type="button"
                                    variant="link"
                                    icon="clear"
                                    busy={action.running === `end-${row.id}`}
                                    onClick={() =>
                                        router.delete(
                                            `/reaction-sets/${set.id}/assignments/${row.id}`,
                                            action.track(`end-${row.id}`, quiet),
                                        )
                                    }
                                >
                                    {t('reaction_sets.end')}
                                </Button>
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {older.total > 0 && (
                <section className="card-body" aria-labelledby="set-older">
                    <h2 id="set-older" className="title-card label-icon">
                        <AppIcon name="history" />
                        {t('reaction_sets.older', { count: older.total })}
                    </h2>
                    <ul className="rows">
                        {older.posts.map((post) => (
                            <li key={post.id} className="flex flex-wrap items-center gap-2 py-2">
                                <Link href={`/posts/${post.id}`} className="link min-w-0 flex-1 break-words">
                                    {post.excerpt || t(`reaction_sets.kind_${post.kind}` as Key)}
                                </Link>
                                <span className="status status-quiet">
                                    {t('reaction_sets.version', { version: post.version })}
                                </span>
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </>
    );
}

function Details({ set, items, topics, kinds }: { set: SetCard; items: Item[]; topics: string[]; kinds: string[] }) {
    const t = useT();
    const form = useForm({
        name: set.name,
        section: set.section,
        post_types: set.postTypes,
        allows_multiple: set.multiple,
        neutral: set.neutral ?? '',
    });

    return (
        <FormCard
            title={t('reaction_sets.details')}
            onSubmit={() => form.patch(`/reaction-sets/${set.id}`, { preserveScroll: true })}
        >
            <SetFields
                data={form.data}
                errors={form.errors}
                topics={topics}
                kinds={kinds}
                onChange={(change) => form.setData((data) => ({ ...data, ...change }))}
            />
            <Select
                label={t('reaction_sets.neutral')}
                name="neutral"
                icon="react"
                value={form.data.neutral}
                options={[
                    { value: '', label: t('reaction_sets.neutral_none'), icon: 'empty' },
                    ...items.map((item) => ({ value: item.key, label: item.label, icon: 'react' as const })),
                ]}
                error={form.errors.neutral}
                onChange={(neutral) => form.setData('neutral', neutral)}
            />
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}

function Assign({ set }: { set: SetCard }) {
    const t = useT();
    const form = useForm({ post_type: set.postTypes[0] ?? '', from: '', until: '' });
    const last = addDays(today(), 730);

    return (
        <FormCard
            title={t('reaction_sets.assign_title')}
            intro={<p className="muted">{t('reaction_sets.assign_intro')}</p>}
            onSubmit={() => form.post(`/reaction-sets/${set.id}/assignments`, { preserveScroll: true })}
        >
            <Select
                label={t('reaction_sets.post_type')}
                name="post_type"
                icon="posts"
                value={form.data.post_type}
                options={set.postTypes.map((kind) => ({
                    value: kind,
                    label: t(`reaction_sets.kind_${kind}` as Key),
                    icon: 'posts' as const,
                }))}
                error={form.errors.post_type}
                onChange={(kind) => form.setData('post_type', kind)}
            />
            <DatePicker
                label={t('reaction_sets.holiday_from')}
                name="from"
                icon="calendar"
                value={form.data.from}
                max={last}
                onChange={(from) => form.setData('from', from)}
                error={form.errors.from}
            />
            <DatePicker
                label={t('reaction_sets.holiday_until')}
                name="until"
                icon="calendar"
                value={form.data.until}
                max={last}
                onChange={(until) => form.setData('until', until)}
                error={form.errors.until}
            />
            <ErrorText>{(form.errors as Record<string, string>).set}</ErrorText>
            <Button icon="check" busy={form.processing}>
                {t('reaction_sets.assign')}
            </Button>
        </FormCard>
    );
}

ReactionSetPage.layout = inApp<Props>(({ set }) => ({ title: set.name }));
