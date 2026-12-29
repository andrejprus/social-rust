import { useState } from 'react';

import { AppIcon, iconGroups, iconSizes, type IconName, type IconSize } from '../components/AppIcon';
import { FilterPanel, type FilterValues } from '../components/FilterPanel';
import { Spinner } from '../components/Loading';
import { StatusBadge, statuses, type StatusName } from '../components/StatusBadge';
import { useT } from '../lib/i18n';
import { routeIcons } from '../lib/routes';
import { inApp } from '../layouts/frames';

type Group = keyof typeof iconGroups;

const groups = Object.keys(iconGroups) as Group[];
const groupIcons: Record<Group, IconName> = {
    action: 'edit',
    sign: 'forward',
    data: 'about',
    status: 'success',
    section: 'sections',
};
const states = ['default', 'active', 'disabled', 'busy'] as const;
const stateIcons: Record<(typeof states)[number], IconName> = {
    default: 'pending',
    active: 'success',
    disabled: 'forbidden',
    busy: 'planned',
};
const sizeIcons: Record<IconSize, IconName> = { sm: 'narrower', md: 'catalog', lg: 'wider' };

/** The examples for a designer: every key by purpose, in each size and state. */
export default function IconCatalog() {
    const t = useT();
    const [filters, setFilters] = useState<FilterValues>({ purpose: '', size: '', state: '' });
    const chosen = (values: FilterValues) => groups.filter((group) => !values.purpose || values.purpose === group);
    const count = (values: FilterValues) =>
        chosen(values).reduce((sum, group) => sum + Object.keys(iconGroups[group]).length, 0);
    const any = { value: '', label: t('catalog.any'), icon: 'list-check' as const };
    const size = (filters.size || 'md') as IconSize;
    const state = filters.state || 'default';

    return (
        <>
            <h1 className="title-page">{t('catalog.title')}</h1>
            <p className="muted">{t('catalog.text')}</p>
            <FilterPanel
                fields={[
                    {
                        name: 'purpose',
                        label: t('catalog.purpose'),
                        icon: 'sections',
                        options: [
                            any,
                            ...groups.map((group) => ({
                                value: group,
                                label: t(`catalog.group_${group}`),
                                icon: groupIcons[group],
                            })),
                        ],
                    },
                    {
                        name: 'state',
                        label: t('catalog.state'),
                        icon: 'success',
                        options: [
                            any,
                            ...states.map((value) => ({
                                value,
                                label: t(`catalog.state_${value}`),
                                icon: stateIcons[value],
                            })),
                        ],
                    },
                    {
                        name: 'size',
                        label: t('catalog.size'),
                        icon: 'wider',
                        options: [
                            any,
                            ...iconSizes.map((value) => ({
                                value,
                                label: t(`catalog.size_${value}`),
                                icon: sizeIcons[value],
                            })),
                        ],
                    },
                ]}
                value={filters}
                total={count({})}
                count={count}
                onApply={setFilters}
            />
            {chosen(filters).map((group) => (
                <section key={group} className="card-body">
                    <h2 className="title-card">{t(`catalog.group_${group}`)}</h2>
                    <ul className="catalog-grid">
                        {(Object.keys(iconGroups[group]) as IconName[]).map((name) => (
                            <li key={name} className="catalog-cell" data-state={state}>
                                {state === 'busy' ? <Spinner /> : <AppIcon name={name} size={size} />}
                                <code>{name}</code>
                            </li>
                        ))}
                    </ul>
                </section>
            ))}
            <section className="card-body form-stack">
                <h2 className="title-card">{t('catalog.statuses')}</h2>
                <ul className="flex flex-wrap gap-3">
                    {(Object.keys(statuses) as StatusName[]).map((status) => (
                        <li key={status}>
                            <StatusBadge status={status} />
                        </li>
                    ))}
                </ul>
            </section>
            <section className="card-body">
                <h2 className="title-card">{t('catalog.routes')}</h2>
                <ul className="rows">
                    {Object.entries(routeIcons).map(([route, icon]) => (
                        <li key={route} className="row">
                            <AppIcon name={icon} />
                            <code className="min-w-0 flex-1 break-all">{route}</code>
                            <code>{icon}</code>
                        </li>
                    ))}
                </ul>
            </section>
        </>
    );
}

IconCatalog.layout = inApp((_, t) => ({ title: t('catalog.title'), sidebars: false }));
