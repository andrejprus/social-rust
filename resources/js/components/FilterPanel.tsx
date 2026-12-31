import { useState, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { DatePicker } from './DatePicker';
import { Dialog } from './Dialog';
import { Form } from './Form';
import { Select, type Option } from './Select';
import { Button, Field } from './ui';

export type FilterField = { name: string; label: string; icon: IconName } & (
    | {
          /** The choice with the empty value means "do not filter". */
          options: Option[];
      }
    | { date: true }
    | { text: true }
);

export type FilterValues = Record<string, string>;

/**
 * The filters of a list: a panel that says how many rows would match before anything is
 * applied, and the active conditions above the list, each removable.
 */
export function FilterPanel({
    fields,
    value,
    total,
    count,
    status,
    busy = false,
    onApply,
}: {
    fields: FilterField[];
    value: FilterValues;
    total?: number;
    /** How many rows these values would leave, where the page holds them all. */
    count?: (values: FilterValues) => number;
    /** Says the same for a list only the server can count. */
    status?: (values: FilterValues) => ReactNode;
    busy?: boolean;
    onApply: (values: FilterValues) => void;
}) {
    const t = useT();
    const [draft, setDraft] = useState<FilterValues | null>(null);
    const none = Object.fromEntries(fields.map((field) => [field.name, '']));
    const active = fields.filter((field) => value[field.name]);
    const apply = (values: FilterValues) => {
        setDraft(null);
        onApply(values);
    };
    // A value nobody offers, from a typed address, is still shown so it can be removed.
    const chosen = (field: FilterField) =>
        !('options' in field)
            ? value[field.name]
            : (field.options.find((option) => option.value === value[field.name])?.label ?? t('filter.unknown'));

    return (
        <div className="filter-bar">
            <Button
                type="button"
                variant="secondary"
                icon="filter"
                busy={busy}
                aria-label={active.length > 0 ? t('filter.title_count', { count: active.length }) : undefined}
                onClick={() => setDraft(value)}
            >
                {t('filter.title')}
                {active.length > 0 && (
                    <span aria-hidden="true" className="count">
                        {active.length}
                    </span>
                )}
            </Button>
            {active.length > 0 && (
                <ul className="chips" aria-label={t('filter.active')}>
                    {active.map((field) => (
                        <li key={field.name}>
                            <Button
                                type="button"
                                variant="secondary"
                                busy={busy}
                                className="chip"
                                aria-label={t('filter.remove', { name: `${field.label}: ${chosen(field)}` })}
                                onClick={() => apply({ ...value, [field.name]: '' })}
                            >
                                <AppIcon name={field.icon} />
                                {`${field.label}: ${chosen(field)}`}
                                <AppIcon name="clear" />
                            </Button>
                        </li>
                    ))}
                </ul>
            )}
            <Dialog open={draft !== null} title={t('filter.title')} icon="filter" onClose={() => setDraft(null)}>
                {draft && (
                    <Form title={t('filter.form_title')} level={3} method="get" onSubmit={() => apply(draft)}>
                        {fields.map((field) => {
                            const common = {
                                name: field.name,
                                label: field.label,
                                icon: field.icon,
                                value: draft[field.name] ?? '',
                                onChange: (next: string) => setDraft({ ...draft, [field.name]: next }),
                            };

                            if ('text' in field) {
                                return (
                                    <Field
                                        key={field.name}
                                        {...common}
                                        maxLength={150}
                                        onChange={(event) => common.onChange(event.target.value)}
                                    />
                                );
                            }

                            return 'date' in field ? (
                                <DatePicker key={field.name} {...common} />
                            ) : (
                                <Select key={field.name} {...common} options={field.options} />
                            );
                        })}
                        {status ? (
                            status(draft)
                        ) : (
                            <p role="status" className="muted">
                                {t('filter.matches', { count: count?.(draft) ?? 0, total: total ?? 0 })}
                            </p>
                        )}
                        <div className="flex flex-wrap justify-end gap-2">
                            <Button
                                type="button"
                                variant="secondary"
                                icon="clear"
                                busy={busy}
                                onClick={() => apply(none)}
                            >
                                {t('filter.reset')}
                            </Button>
                            <Button icon="check" busy={busy}>
                                {t('filter.apply')}
                            </Button>
                        </div>
                    </Form>
                )}
            </Dialog>
        </div>
    );
}
