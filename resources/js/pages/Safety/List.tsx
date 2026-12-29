import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog, Dialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form, FormCard } from '../../components/Form';
import { Pending, Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { Select } from '../../components/Select';
import { Avatar, Button, EmptyState, ErrorText, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { BlockMode } from '../../types';
import { durations, type Duration } from './Block';

export interface BlockRow {
    id: number;
    name: string;
    mode: BlockMode;
    reason: string | null;
    startedAt: string;
    endsAt: string | null;
    version: number;
}

export interface Blocks {
    items: BlockRow[];
    total: number;
    previous: string | null;
    next: string | null;
}

const filled = (values: FilterValues) => Object.fromEntries(Object.entries(values).filter(([, value]) => value));

export default function SafetyList({
    blocks,
    filters,
    total,
    quietAvailable,
}: {
    blocks: Blocks;
    filters: { mode: string; term: string; from: string; to: string };
    total: number;
    quietAvailable: boolean;
}) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const errors = usePage().props.errors;
    const [extending, setExtending] = useState<number | null>(null);
    const [asking, setAsking] = useState<BlockRow | null>(null);
    // Read from the latest list, so a second try carries the version that is stored now.
    const extended = blocks.items.find((row) => row.id === extending);

    const fields: FilterField[] = [
        // One kind alone would be a filter that changes nothing.
        ...(quietAvailable
            ? [
                  {
                      name: 'mode',
                      label: t('safety.filter_mode'),
                      icon: 'forbidden' as const,
                      options: [
                          { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const },
                          { value: 'block', label: t('safety.mode_block'), icon: 'forbidden' as const },
                          { value: 'quiet', label: t('safety.mode_quiet'), icon: 'hide' as const },
                      ],
                  },
              ]
            : []),
        {
            name: 'term',
            label: t('safety.filter_term'),
            icon: 'joined',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                { value: 'permanent', label: t('safety.term_permanent'), icon: 'lock' },
                { value: 'temporary', label: t('safety.term_temporary'), icon: 'joined' },
            ],
        },
        { name: 'from', label: t('safety.filter_from'), icon: 'calendar', date: true },
        { name: 'to', label: t('safety.filter_to'), icon: 'calendar', date: true },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/settings/blocks',
            filled(values),
            action.track('list', { preserveScroll: true, preserveState: true }),
        );
    const lift = (row: BlockRow) =>
        router.delete(
            `/settings/blocks/${row.id}`,
            action.track(`lift-${row.id}`, {
                data: { confirmed: row.mode === 'block' },
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setAsking(null),
                onError: () => setAsking(null),
            }),
        );

    return (
        <SettingsLayout title={t('settings.blocks')}>
            <AddByHandle />
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="forbidden" />
                    {t('safety.list_title')}
                </h2>
                <FilterPanel
                    fields={fields}
                    value={filters}
                    busy={action.running === 'list'}
                    status={(values) => <LiveCount values={values} total={total} />}
                    onApply={apply}
                />
                {/* A change that was refused once the dialog is gone. */}
                {!extended && <ErrorText>{errors.version ?? errors.confirmed}</ErrorText>}
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : total === 0 ? (
                    <EmptyState icon="forbidden" title={t('safety.empty_title')} text={t('safety.empty_text')} />
                ) : blocks.items.length === 0 ? (
                    <p className="muted">{t('filter.none')}</p>
                ) : (
                    <ul className="rows">
                        {blocks.items.map((row) => (
                            <li key={row.id} className="row flex-wrap">
                                <Avatar user={{ name: row.name, avatarUrl: null }} className="avatar-small" />
                                <div className="min-w-0 flex-1 basis-48">
                                    <p className="font-semibold break-words">{row.name}</p>
                                    <p className="muted label-icon">
                                        <AppIcon name={row.mode === 'block' ? 'forbidden' : 'hide'} />
                                        {t(row.mode === 'block' ? 'safety.mode_block' : 'safety.mode_quiet')}
                                    </p>
                                    <p className="muted">
                                        <When text="safety.since" at={row.startedAt} />
                                    </p>
                                    <p className="muted">
                                        {row.endsAt ? <When text="safety.until" at={row.endsAt} /> : t('safety.no_end')}
                                    </p>
                                    {row.reason && (
                                        <p className="muted break-words">{t('safety.note', { text: row.reason })}</p>
                                    )}
                                </div>
                                <div className="flex flex-wrap gap-2">
                                    {row.endsAt && (
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            icon="create"
                                            aria-label={t('safety.extend_label', { name: row.name })}
                                            onClick={() => setExtending(row.id)}
                                        >
                                            {t('safety.extend')}
                                        </Button>
                                    )}
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="check"
                                        busy={action.running === `lift-${row.id}`}
                                        aria-label={t(
                                            row.mode === 'block' ? 'safety.unblock_label' : 'safety.lift_label',
                                            { name: row.name },
                                        )}
                                        // A quiet restriction goes at once; a block is asked about first.
                                        onClick={() => (row.mode === 'block' ? setAsking(row) : lift(row))}
                                    >
                                        {t(row.mode === 'block' ? 'block.unblock' : 'block.lift')}
                                    </Button>
                                </div>
                            </li>
                        ))}
                    </ul>
                )}
                <Pager
                    label={t('safety.list_title')}
                    previous={blocks.previous}
                    next={blocks.next}
                    visit={action.track('list')}
                />
            </section>
            <Dialog open={!!extended} title={t('safety.extend')} icon="create" onClose={() => setExtending(null)}>
                {extended && <Extend row={extended} onDone={() => setExtending(null)} />}
            </Dialog>
            <ConfirmDialog
                open={asking !== null}
                title={t('block.unblock_title', { name: asking?.name ?? '' })}
                text={t('block.unblock_text')}
                confirmLabel={t('block.unblock')}
                icon="check"
                variant="primary"
                busy={action.running !== null}
                onClose={() => setAsking(null)}
                onConfirm={() => asking && lift(asking)}
            />
        </SettingsLayout>
    );
}

function AddByHandle() {
    const t = useT();
    const form = useForm({ handle: '' });

    return (
        <FormCard
            title={t('safety.add_title')}
            intro={<p className="muted">{t('safety.add_intro')}</p>}
            onSubmit={() => form.get('/settings/blocks/new', { preserveState: true, preserveScroll: true })}
        >
            <Field
                label={t('safety.add_handle')}
                name="handle"
                icon="at"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                maxLength={100}
                value={form.data.handle}
                onChange={(event) => form.setData('handle', event.target.value)}
                error={form.errors.handle}
            />
            <Button icon="forward" busy={form.processing}>
                {t('safety.add_submit')}
            </Button>
        </FormCard>
    );
}

function Extend({ row, onDone }: { row: BlockRow; onDone: () => void }) {
    const t = useT();
    const form = useForm({ duration: 'week' as Duration });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <Form
            title={t('safety.extend_label', { name: row.name })}
            level={3}
            intro={<p className="muted">{t('safety.extend_intro')}</p>}
            onSubmit={() => {
                form.transform((data) => ({ ...data, version: row.version }));
                form.patch(`/settings/blocks/${row.id}`, {
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: onDone,
                });
            }}
        >
            <Select
                label={t('safety.extend_by')}
                name="duration"
                icon="calendar"
                value={form.data.duration}
                options={durations.map((duration) => ({
                    value: duration,
                    label: t(`block.duration_${duration}`),
                    icon: duration === 'permanent' ? 'lock' : 'calendar',
                }))}
                onChange={(duration) => form.setData('duration', duration as Duration)}
                error={errors.duration}
            />
            <ErrorText>{errors.version}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('safety.extend')}
            </Button>
        </Form>
    );
}

/**
 * A moment in the reader's own time zone. The server and the first render show the UTC day,
 * since only the browser knows the zone.
 */
function When({ text, at }: { text: 'safety.since' | 'safety.until'; at: string }) {
    const t = useT();
    const { locale } = usePage().props;
    const [local, setLocal] = useState('');

    useEffect(() => {
        setLocal(
            new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'medium', timeStyle: 'short' }).format(
                new Date(at),
            ),
        );
    }, [at, locale]);

    return <time dateTime={at}>{t(text, { date: local || at.slice(0, 10) })}</time>;
}

/** How many entries the filters being chosen would leave, asked of the server. */
function LiveCount({ values, total }: { values: FilterValues; total: number }) {
    const t = useT();
    const query = new URLSearchParams(filled(values)).toString();
    const [answer, setAnswer] = useState<{ asked: string; count: number } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        const abort = new AbortController();
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        fetch(`/settings/blocks/count?${query}`, { headers: { Accept: 'application/json' }, signal: abort.signal })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then(({ count }: { count: number }) => setAnswer({ asked: query, count }))
            .catch(() => {
                if (!abort.signal.aborted) setAnswer('failed');
            });

        return () => abort.abort();
    }, [query, attempt]);

    const failed = answer === 'failed';
    const count = answer !== null && answer !== 'failed' && answer.asked === query ? answer.count : null;

    return (
        <div className="reach-line">
            <Pending
                busy={!failed && count === null}
                label={t('safety.counting')}
                error={failed ? t('safety.count_failed') : undefined}
                onRetry={() => setAttempt((tries) => tries + 1)}
            >
                {count !== null && (
                    <p role="status" className="muted">
                        {t('filter.matches', { count, total })}
                    </p>
                )}
            </Pending>
        </div>
    );
}
