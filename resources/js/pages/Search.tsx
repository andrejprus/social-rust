import { Link } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import { SearchForm } from '../components/SearchForm';
import { buttonClass, EmptyState } from '../components/ui';
import { useT } from '../lib/i18n';
import { inApp } from '../layouts/frames';

/** Where the header's search leads. Nothing is searched yet, and the screen says so. */
export default function Search({ query }: { query: string }) {
    const t = useT();

    return (
        <>
            <h1 className="title-page">{t('search.page_title')}</h1>
            <section className="card-body form-stack">
                <SearchForm key={query} initial={query} />
            </section>
            <EmptyState
                icon="search"
                title={t('section.unavailable_title')}
                text={query ? t('search.no_results', { query }) : t('search.unavailable')}
            >
                <Link href="/sections" className={`${buttonClass('secondary')} mt-4`}>
                    <AppIcon name="sections" />
                    {t('action.sections')}
                </Link>
            </EmptyState>
        </>
    );
}

Search.layout = inApp<{ query: string }>(({ query }, t) => ({
    title: query ? t('search.results_title', { query }) : t('search.page_title'),
}));
