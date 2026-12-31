import { Link, router, usePage, useRemember } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import type { PostStage } from '../../components/posts/types';
import { Button, buttonClass, EmptyState, Field } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { useQuietPoll } from '../../lib/poll';
import { inPosts } from '../../layouts/frames';

export interface DraftRow {
    id: string;
    excerpt: string;
    stage: PostStage;
    format: 'text' | 'image' | 'mixed' | 'poll';
    readiness: number;
    purpose: string | null;
    updatedAt: string;
}

/** What a change on this screen can alter; the rest of the page stays as it is. */
const CHANGED = ['drafts', 'filters', 'total', 'unused', 'status', 'navigation'];

const REFRESH_MS = 60_000;

export default function Drafts({
    drafts,
    total,
    unused,
    abandonedDays,
    filters,
}: {
    drafts: { items: DraftRow[]; total: number; previous: string | null; next: string | null };
    total: number;
    /** Uploaded pictures that nothing shows any more. */
    unused: number;
    abandonedDays: number;
    filters: { scope: string; q: string; state: string; sort: string };
}) {
    const t = useT();
    const action = useAction<'list' | 'search' | `shelf:${string}` | 'free' | 'delete'>();
    const { url } = usePage();
    // Drafts written in another tab or on another device join the list by themselves.
    useQuietPoll(REFRESH_MS, { only: ['drafts', 'total', 'unused'] });
    const refreshing = useLatched(action.running === 'list' || action.running === 'search');
    const [words, setWords] = useRemember(filters.q, 'drafts-words');
    const [asking, setAsking] = useState<{ kind: 'free' } | { kind: 'delete'; id: string } | null>(null);

    const fields: FilterField[] = [
        {
            name: 'scope',
            label: t('posts.draft_scope'),
            icon: 'user',
            options: [
                { value: '', label: t('posts.scope_personal'), icon: 'user' },
                { value: 'editorial', label: t('posts.scope_editorial'), icon: 'groups' },
            ],
        },
        {
            name: 'state',
            label: t('posts.draft_state'),
            icon: 'pending',
            options: [
                { value: '', label: t('posts.state_active'), icon: 'edit' },
                { value: 'shelved', label: t('posts.state_shelved'), icon: 'saved' },
                { value: 'abandoned', label: t('posts.state_abandoned', { days: abandonedDays }), icon: 'history' },
                { value: 'pending', label: t('posts.state_pending'), icon: 'upload' },
            ],
        },
        {
            name: 'sort',
            label: t('posts.draft_sort'),
            icon: 'list-check',
            options: [
                { value: '', label: t('posts.sort_updated'), icon: 'history' },
                { value: 'readiness', label: t('posts.sort_readiness'), icon: 'done' },
            ],
        },
    ];
    const show = (name: 'list' | 'search', values: FilterValues) =>
        router.get(
            '/posts/drafts',
            filled(values),
            action.track(name, { only: ['drafts', 'filters', 'status'], preserveScroll: true, preserveState: true }),
        );
    const editorial = filters.scope === 'editorial';

    return (
        <>
            {total > 0 && (
                <>
                    <section className="card-body form-stack">
                        <Form
                            title={t('posts.search_drafts')}
                            icon="search"
                            role="search"
                            method="get"
                            onSubmit={() => show('search', { ...filters, q: words.trim() })}
                        >
                            <Field
                                label={t('posts.search_words')}
                                icon="search"
                                type="search"
                                maxLength={100}
                                value={words}
                                onChange={(event) => setWords(event.target.value)}
                            />
                            <Button icon="search" busy={action.running === 'search'}>
                                {t('search.submit')}
                            </Button>
                        </Form>
                    </section>
                    <FilterPanel
                        fields={fields}
                        value={filters}
                        status={(values) => (
                            <LiveCount url="/posts/drafts/count" values={{ ...values, q: filters.q }} total={total} />
                        )}
                        busy={action.running === 'list'}
                        onApply={(values) => show('list', { ...values, q: filters.q })}
                    />
                </>
            )}
            {refreshing ? (
                <Skeleton shape="post" />
            ) : editorial ? (
                <EmptyState icon="groups" title={t('posts.editorial_title')} text={t('posts.editorial_text')} />
            ) : total === 0 ? (
                <EmptyState icon="edit" title={t('posts.no_drafts_title')} text={t('posts.no_drafts_text')} />
            ) : drafts.items.length === 0 ? (
                <p className="muted">{t('filter.none')}</p>
            ) : (
                <ul className="form-stack">
                    {drafts.items.map((draft) => (
                        <li key={draft.id} className="card-body form-stack">
                            <h2 className="font-semibold break-words">{t('posts.untitled')}</h2>
                            <p className="break-words">{draft.excerpt || t('posts.no_words')}</p>
                            {draft.purpose && (
                                <p className="muted label-icon break-words">
                                    <AppIcon name="compare" />
                                    {t('posts.branch_of', { purpose: draft.purpose })}
                                </p>
                            )}
                            <label className="block">
                                <span className="muted">{t('posts.readiness', { percent: draft.readiness })}</span>
                                <progress className="progress" max={100} value={draft.readiness} />
                            </label>
                            <p className="muted">
                                <When text="posts.saved_on" at={draft.updatedAt} time />
                            </p>
                            <div className="flex flex-wrap gap-2">
                                <Link href={`/posts/${draft.id}/edit`} className={buttonClass()}>
                                    <AppIcon name="edit" />
                                    {t('posts.resume')}
                                </Link>
                                <Link href={`/posts/${draft.id}/versions`} className={buttonClass('secondary')}>
                                    <AppIcon name="history" />
                                    {t('posts.versions')}
                                </Link>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon={draft.stage === 'shelved' ? 'undo' : 'saved'}
                                    disabled={action.running !== null}
                                    busy={action.running === `shelf:${draft.id}`}
                                    onClick={() => {
                                        const options = action.track(`shelf:${draft.id}`, {
                                            only: CHANGED,
                                            preserveScroll: true,
                                        });
                                        if (draft.stage === 'shelved')
                                            router.delete(`/posts/${draft.id}/shelf`, options);
                                        else router.put(`/posts/${draft.id}/shelf`, {}, options);
                                    }}
                                >
                                    {t(draft.stage === 'shelved' ? 'posts.unshelve' : 'posts.shelve')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="delete"
                                    onClick={() => setAsking({ kind: 'delete', id: draft.id })}
                                >
                                    {t('posts.delete_draft')}
                                </Button>
                            </div>
                        </li>
                    ))}
                </ul>
            )}
            <Pager label={t('posts.pages')} previous={drafts.previous} next={drafts.next} />
            {unused > 0 && (
                <section className="card-body form-stack" aria-label={t('posts.unused_title')}>
                    <p className="muted">{t('posts.unused_text', { count: unused })}</p>
                    <Button type="button" variant="secondary" icon="delete" onClick={() => setAsking({ kind: 'free' })}>
                        {t('posts.free_unused')}
                    </Button>
                </section>
            )}
            <ConfirmDialog
                open={asking?.kind === 'free'}
                title={t('posts.free_unused_title')}
                text={t('posts.free_unused_text', { count: unused })}
                confirmLabel={t('posts.free_unused')}
                icon="delete"
                busy={action.running === 'free'}
                onConfirm={() =>
                    router.delete(
                        '/posts/drafts/unused-pictures',
                        action.track('free', { only: CHANGED, onSuccess: () => setAsking(null) }),
                    )
                }
                onClose={() => setAsking(null)}
            />
            <ConfirmDialog
                open={asking?.kind === 'delete'}
                title={t('posts.delete_draft_title')}
                text={t('posts.delete_draft_text')}
                confirmLabel={t('posts.delete_draft')}
                icon="delete"
                busy={action.running === 'delete'}
                onConfirm={() => {
                    if (asking?.kind !== 'delete') return;
                    router.delete(
                        `/posts/${asking.id}`,
                        action.track('delete', {
                            only: CHANGED,
                            data: { from: url },
                            onSuccess: () => setAsking(null),
                        }),
                    );
                }}
                onClose={() => setAsking(null)}
            />
        </>
    );
}

Drafts.layout = inPosts((_, t) => t('posts.drafts'), '/posts/drafts');
