import { router, useForm } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../AppIcon';
import { ConfirmDialog, Dialog } from '../Dialog';
import { FilePicker } from '../FilePicker';
import { Form } from '../Form';
import { SignMark } from './ReactionGlyph';
import { SortableList } from '../SortableList';
import { Button, ErrorText, Field } from '../ui';
import { useT, type Key } from '../../lib/i18n';
import type { SetCard } from './sets';

export interface Item {
    id: number;
    key: string;
    label: string;
    image: string;
    warnings: string[];
    retired: boolean;
    quick: number | null;
}

/** The most sent at all; the check of the badge asks for less and says so. */
const MAX_BYTES = 1024 * 1024;

/**
 * The quick bar after the list was put in a new order. It is the top of the list: a sign
 * brought up into it joins, one carried below it leaves, and two signs that only changed
 * places across its edge change places in it.
 */
export function quickAfter(before: string[], after: string[], quick: string[], most: number): string[] {
    const count = quick.length;
    const moves = after.map((key, at) => ({ key, at, far: Math.abs(at - before.indexOf(key)) }));
    const farthest = Math.max(0, ...moves.map((move) => move.far));
    const moved = moves.filter((move) => move.far === farthest);
    const one = farthest > 0 && moved.length === 1 ? moved[0]! : null;
    if (count === 0) return after[0] !== before[0] ? after.slice(0, 1) : [];
    if (one && !quick.includes(one.key) && one.at < count) return after.slice(0, Math.min(count + 1, most));
    if (one && quick.includes(one.key) && one.at >= count) return after.slice(0, count - 1);

    return after.slice(0, count);
}

/** The items as they would be with this quick bar and order, before the server says. */
function arranged(items: Item[], quick: string[], order: string[]): Item[] {
    const placed = items.map((item) => {
        const at = quick.indexOf(item.key);

        return { ...item, quick: at < 0 ? null : at };
    });
    const rank = (item: Item) => (item.quick === null ? quick.length + order.indexOf(item.key) : item.quick);

    return placed.sort((one, other) => rank(one) - rank(other));
}

export function SetSigns({
    set,
    items,
    limits,
    errors,
}: {
    set: SetCard;
    items: Item[];
    limits: { items: number; quick: number };
    errors: Record<string, string | undefined>;
}) {
    const t = useT();
    const [removing, setRemoving] = useState<Item | null>(null);
    const [naming, setNaming] = useState<Item | null>(null);
    const [busy, setBusy] = useState(false);
    /** The sign whose place in the quick row is being saved. */
    const [saving, setSaving] = useState<string | null>(null);
    const active = items.filter((item) => !item.retired);
    const retired = items.filter((item) => item.retired);
    const quick = active.filter((item) => item.quick !== null).map((item) => item.key);
    const options = { preserveScroll: true, preserveState: true, only: ['items', 'set', 'errors', 'status'] };

    const save = (keys: string[], order: string[] = active.map((item) => item.key)) => {
        router
            .optimistic<{ items: Item[] }>((props) => ({ items: arranged(props.items, keys, order) }))
            .put(`/reaction-sets/${set.id}/quick`, { keys, order }, { ...options, onFinish: () => setSaving(null) });
    };
    const remove = (item: Item) => {
        setBusy(true);
        router
            .optimistic<{ items: Item[] }>((props) => ({
                items: set.published
                    ? props.items.map((other) =>
                          other.id === item.id ? { ...other, retired: true, quick: null } : other,
                      )
                    : props.items.filter((other) => other.id !== item.id),
            }))
            .delete(`/reaction-items/${item.id}`, {
                ...options,
                onFinish: () => {
                    setBusy(false);
                    setRemoving(null);
                },
            });
    };
    const row = (item: Item) => (
        <span className="flex min-w-0 flex-wrap items-center gap-2">
            <SignMark label={item.label} image={item.image} named />
            <span className="break-words font-semibold">{item.label}</span>
            {item.quick !== null && <span className="status status-ok">{t('reaction_sets.in_quick')}</span>}
            {item.key === set.neutral && <span className="status status-quiet">{t('reaction_sets.neutral_mark')}</span>}
            {item.warnings.map((warning) => (
                <span key={warning} className="status status-warn">
                    {t(`reaction_sets.warning_${warning}` as Key)}
                </span>
            ))}
        </span>
    );

    return (
        <section className="card-body form-stack" aria-labelledby="set-signs">
            <h2 id="set-signs" className="title-card label-icon">
                <AppIcon name="react" />
                {t('reaction_sets.signs')}
            </h2>
            <p className="muted">{t('reaction_sets.quick_hint', { max: limits.quick })}</p>
            <ErrorText>{errors.keys ?? errors.sign}</ErrorText>
            {active.length === 0 ? (
                <p className="muted">{t('reaction_sets.no_signs')}</p>
            ) : (
                <SortableList
                    label={t('reaction_sets.signs')}
                    items={active}
                    keyOf={(item) => item.key}
                    nameOf={(item) => item.label}
                    onReorder={(next) => {
                        const before = active.map((item) => item.key);
                        const after = next.map((item) => item.key);
                        save(quickAfter(before, after, quick, limits.quick), after);
                    }}
                >
                    {(item) => (
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            {row(item)}
                            <span className="flex flex-wrap gap-2">
                                <Button
                                    type="button"
                                    variant="link"
                                    icon={item.quick === null ? 'move-up' : 'move-down'}
                                    disabled={item.quick === null && quick.length >= limits.quick}
                                    busy={saving === item.key}
                                    onClick={() => {
                                        setSaving(item.key);
                                        save(
                                            item.quick === null
                                                ? [...quick, item.key]
                                                : quick.filter((key) => key !== item.key),
                                        );
                                    }}
                                >
                                    {t(item.quick === null ? 'reaction_sets.to_quick' : 'reaction_sets.from_quick')}
                                </Button>
                                {!set.published && (
                                    <Button type="button" variant="link" icon="edit" onClick={() => setNaming(item)}>
                                        {t('reaction_sets.rename')}
                                    </Button>
                                )}
                                <Button
                                    type="button"
                                    variant="link"
                                    icon={set.published ? 'hide' : 'delete'}
                                    onClick={() => setRemoving(item)}
                                >
                                    {t(set.published ? 'reaction_sets.retire' : 'reaction_sets.delete')}
                                </Button>
                            </span>
                        </div>
                    )}
                </SortableList>
            )}
            {retired.length > 0 && (
                <div>
                    <h3 className="font-semibold">{t('reaction_sets.retired')}</h3>
                    <ul className="rows">
                        {retired.map((item) => (
                            <li key={item.id} className="py-2">
                                {row(item)}
                            </li>
                        ))}
                    </ul>
                </div>
            )}
            {!set.published && !set.closed && active.length < limits.items && <NewSign set={set} />}
            {!set.published && set.closed && <p className="muted">{t('reaction_sets.closed_note')}</p>}
            <ConfirmDialog
                open={removing !== null}
                title={t(set.published ? 'reaction_sets.retire_title' : 'reaction_sets.delete_title')}
                text={t(set.published ? 'reaction_sets.retire_text' : 'reaction_sets.delete_text', {
                    name: removing?.label ?? '',
                })}
                confirmLabel={t(set.published ? 'reaction_sets.retire' : 'reaction_sets.delete')}
                icon={set.published ? 'hide' : 'delete'}
                busy={busy}
                onConfirm={() => removing && remove(removing)}
                onClose={() => setRemoving(null)}
            />
            <Dialog
                open={naming !== null}
                title={t('reaction_sets.rename_title')}
                icon="edit"
                onClose={() => setNaming(null)}
            >
                {naming && <Rename item={naming} onDone={() => setNaming(null)} />}
            </Dialog>
        </section>
    );
}

function Rename({ item, onDone }: { item: Item; onDone: () => void }) {
    const t = useT();
    const form = useForm({ label: item.label });

    return (
        <Form
            title={t('reaction_sets.label')}
            level={3}
            onSubmit={() => form.patch(`/reaction-items/${item.id}`, { preserveScroll: true, onSuccess: onDone })}
        >
            <Field
                label={t('reaction_sets.label')}
                icon="edit"
                value={form.data.label}
                maxLength={24}
                error={form.errors.label}
                onChange={(event) => form.setData('label', event.target.value)}
            />
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </Form>
    );
}

function NewSign({ set }: { set: SetCard }) {
    const t = useT();
    const form = useForm<{ label: string; image: File | null }>({ label: '', image: null });

    return (
        <Form
            title={t('reaction_sets.add_title')}
            level={3}
            onSubmit={() =>
                form.post(`/reaction-sets/${set.id}/items`, {
                    preserveScroll: true,
                    forceFormData: true,
                    onSuccess: () => form.reset(),
                })
            }
        >
            <Field
                label={t('reaction_sets.label')}
                icon="edit"
                name="label"
                value={form.data.label}
                maxLength={24}
                error={form.errors.label}
                onChange={(event) => form.setData('label', event.target.value)}
            />
            <FilePicker
                label={t('reaction_sets.badge')}
                name="image"
                accept="image/png"
                maxBytes={MAX_BYTES}
                hint={t('reaction_sets.badge_hint')}
                value={form.data.image}
                error={form.errors.image}
                onChange={(image) => form.setData('image', image)}
            />
            {form.progress && <progress className="progress" max={100} value={form.progress.percentage} />}
            <Button icon="upload" busy={form.processing}>
                {t('reaction_sets.add')}
            </Button>
        </Form>
    );
}
