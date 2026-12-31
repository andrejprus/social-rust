import { router, useForm, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog, Dialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Form, FormCard } from '../../components/Form';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { Select } from '../../components/Select';
import { When } from '../../components/When';
import { Avatar, Button, EmptyState, ErrorText, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { BlockMode } from '../../types';
import { durations, type Duration } from './Block';
import { inSettings } from '../../layouts/frames';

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

/** What a change on this screen can alter; the rest of the page stays as it is. */
const CHANGED = ['blocks', 'total', 'status', 'navigation'];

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
            action.track('list', {
                only: ['blocks', 'filters', 'total', 'status'],
                preserveScroll: true,
                preserveState: true,
            }),
        );
    const lift = (row: BlockRow) =>
        router.delete(
            `/settings/blocks/${row.id}`,
            action.track(`lift-${row.id}`, {
                data: { confirmed: row.mode === 'block' },
                only: CHANGED,
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setAsking(null),
                onError: () => setAsking(null),
            }),
        );

    return (
        <>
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
                    status={(values) => <LiveCount url="/settings/blocks/count" values={values} total={total} />}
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
                                        <When text="safety.since" at={row.startedAt} time />
                                    </p>
                                    <p className="muted">
                                        {row.endsAt ? (
                                            <When text="safety.until" at={row.endsAt} time />
                                        ) : (
                                            t('safety.no_end')
                                        )}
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
        </>
    );
}

function AddByHandle() {
    const t = useT();
    const form = useForm({ handle: '' });

    return (
        <FormCard
            title={t('safety.add_title')}
            method="get"
            action="/settings/blocks/new"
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
                    only: CHANGED,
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

SafetyList.layout = inSettings((_, t) => t('settings.blocks'));
