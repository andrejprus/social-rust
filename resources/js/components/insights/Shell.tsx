import { Link, router, usePage } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from '../FilterPanel';
import { sourceIcons, type InsightsProps } from './types';

const formatIcons = { text: 'posts', image: 'photo', mixed: 'list', poll: 'polls' } as const;

/** The heading, the screens and the filters every screen of the statistics shares. */
export function InsightsShell({
    screens,
    filters,
    sources,
    choices,
    children,
}: InsightsProps & { children: ReactNode }) {
    const t = useT();
    const { url } = usePage();
    const path = url.split('?')[0];
    const [busy, setBusy] = useState(false);
    const kept = (values: FilterValues) => Object.fromEntries(Object.entries(values).filter(([, value]) => value));
    const fields: FilterField[] = [
        {
            name: 'period',
            label: t('insights.period'),
            icon: 'calendar',
            options: [
                { value: '', label: t('insights.days', { count: 28 }), icon: 'calendar' },
                { value: '7', label: t('insights.days', { count: 7 }), icon: 'calendar' },
                { value: '90', label: t('insights.days', { count: 90 }), icon: 'calendar' },
            ],
        },
        { name: 'from', label: t('insights.from'), icon: 'calendar', date: true },
        { name: 'to', label: t('insights.to'), icon: 'calendar', date: true },
        {
            name: 'compare',
            label: t('insights.compare'),
            icon: 'compare',
            options: [
                { value: '', label: t('insights.compare_previous'), icon: 'compare' },
                { value: 'none', label: t('insights.compare_none'), icon: 'clear' },
            ],
        },
        {
            name: 'source',
            label: t('insights.source'),
            icon: 'rss',
            options: [
                { value: '', label: t('insights.all_sources'), icon: 'list' },
                ...sources.map((source) => ({
                    value: source,
                    label: t(`insights.source_${source}` as Key),
                    icon: sourceIcons[source],
                })),
            ],
        },
        {
            name: 'format',
            label: t('insights.format'),
            icon: 'posts',
            options: [
                { value: '', label: t('insights.all_formats'), icon: 'list' },
                ...Object.entries(formatIcons).map(([value, icon]) => ({
                    value,
                    label: t(`insights.format_${value}` as Key),
                    icon,
                })),
            ],
        },
        {
            name: 'post',
            label: t('insights.publication'),
            icon: 'articles',
            options: [
                { value: '', label: t('insights.all_publications'), icon: 'list' },
                ...choices.map((choice) => ({
                    value: choice.id,
                    label: choice.excerpt || t('insights.untitled'),
                    icon: 'articles' as const,
                })),
            ],
        },
    ];

    return (
        <>
            <h1 className="title-page label-icon">
                <AppIcon name="chart-line" />
                {t('insights.title')}
            </h1>
            <nav aria-label={t('insights.title')} className="flex flex-wrap gap-1">
                {screens.map((screen) => (
                    <Link
                        key={screen.key}
                        // The choice of filters goes along to the other screen.
                        href={screen.path}
                        data={kept(filters)}
                        aria-current={path === screen.path ? 'page' : undefined}
                        className="settings-link"
                    >
                        <AppIcon name={screen.icon} />
                        {t(`insights.screen_${screen.key}` as Key)}
                    </Link>
                ))}
            </nav>
            <FilterPanel
                fields={fields}
                value={filters}
                busy={busy}
                status={(values) => (
                    <p role="status" className="muted">
                        {t('insights.matching', {
                            count: choices.filter(
                                (choice) =>
                                    (!values.post || choice.id === values.post) &&
                                    (!values.format || choice.format === values.format),
                            ).length,
                        })}
                    </p>
                )}
                onApply={(values) =>
                    router.get(path, kept(values), {
                        preserveScroll: true,
                        onStart: () => setBusy(true),
                        onFinish: () => setBusy(false),
                    })
                }
            />
            {children}
        </>
    );
}
