import { router } from '@inertiajs/react';

import { useAction } from '../lib/action';
import { useT, type Key } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from './FilterPanel';
import { filled, LiveCount } from './LiveCount';
import { Skeleton } from './Loading';
import { Pager } from './Pager';
import { When } from './When';

export interface Change {
    id: string;
    kind: 'email' | 'email_swap';
    stage: 'await_old' | 'await_new' | 'completed' | 'cancelled' | 'failed' | 'disputed' | 'expired';
    oldEmail: string;
    newEmail: string;
    at: string;
}

export interface Changes {
    items: Change[];
    total: number;
    previous: string | null;
    next: string | null;
}

const KINDS = ['email', 'email_swap'] as const;
const STAGES = ['await_old', 'await_new', 'completed', 'cancelled', 'failed', 'disputed', 'expired'] as const;

/** Every change of the address, newest first, by type, stage and time. */
export function ChangeHistory({ history, filters }: { history: Changes; filters: FilterValues }) {
    const t = useT();
    const action = useAction();
    const choices = (icon: IconName, prefix: string, values: readonly string[]) => [
        { value: '', label: t('credentials.any'), icon },
        ...values.map((value) => ({ value, label: t(`credentials.${prefix}.${value}` as Key), icon })),
    ];
    const fields: FilterField[] = [
        { name: 'type', label: t('credentials.type'), icon: 'mail', options: choices('mail', 'kind', KINDS) },
        { name: 'stage', label: t('credentials.stage'), icon: 'history', options: choices('history', 'in', STAGES) },
        { name: 'from', label: t('credentials.from'), icon: 'calendar', date: true },
        { name: 'to', label: t('credentials.to'), icon: 'calendar', date: true },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/settings/security',
            filled(values),
            action.track('list', { only: ['history', 'filters'], preserveScroll: true, preserveState: true }),
        );
    const busy = action.running === 'list';

    return (
        <section className="card-body space-y-3" aria-labelledby="change-history">
            <h2 id="change-history" className="title-card">
                {t('credentials.history')}
            </h2>
            {history.total > 0 && (
                <FilterPanel
                    fields={fields}
                    value={filters}
                    busy={busy}
                    status={(values) => (
                        <LiveCount url="/settings/changes/count" values={values} total={history.total} />
                    )}
                    onApply={apply}
                />
            )}
            {busy ? (
                <Skeleton shape="list" />
            ) : history.items.length === 0 ? (
                <p className="muted" role="status">
                    {t(history.total === 0 ? 'credentials.no_history' : 'credentials.none_match')}
                </p>
            ) : (
                <ul className="space-y-3">
                    {history.items.map((change) => (
                        <li key={change.id}>
                            <p className="label-icon">
                                <AppIcon name={change.kind === 'email' ? 'mail' : 'move'} />
                                {t(`credentials.kind.${change.kind}`)}: {t(`credentials.in.${change.stage}`)}
                            </p>
                            <p className="muted break-all">
                                {t('credentials.from_to', { old: change.oldEmail, new: change.newEmail })}
                            </p>
                            <p className="muted">
                                <When text="security.on" at={change.at} time />
                            </p>
                        </li>
                    ))}
                </ul>
            )}
            <Pager
                label={t('credentials.history')}
                previous={history.previous}
                next={history.next}
                visit={action.track('list', { only: ['history', 'filters'] })}
            />
        </section>
    );
}
