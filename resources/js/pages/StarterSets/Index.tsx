import { Link } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { SetForm } from '../../components/SetForm';
import { buttonClass, EmptyState } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

export interface SetCard {
    id: number;
    name: string;
    description: string;
    curator: PersonSummary | null;
    authors: number;
}

export default function StarterSets({
    own,
    others,
    candidates,
}: {
    own: SetCard[];
    others: { items: SetCard[]; total: number; previous: string | null; next: string | null };
    candidates: PersonSummary[];
}) {
    const t = useT();
    const id = useId();
    const action = useAction();
    const refreshing = useLatched(action.running === 'list');

    return (
        <>
            <section className="card-body form-stack" aria-labelledby={`${id}-own`}>
                <h2 id={`${id}-own`} className="title-card label-icon">
                    <AppIcon name="star" />
                    {t('sets.yours')}
                </h2>
                {own.length === 0 ? <p className="muted">{t('sets.yours_empty')}</p> : <Cards sets={own} />}
            </section>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {t('sets.others')}
                </h2>
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : others.items.length === 0 ? (
                    <EmptyState icon="star" title={t('sets.empty_title')} text={t('sets.empty_text')} />
                ) : (
                    <Cards sets={others.items} />
                )}
                <Pager
                    label={t('sets.others')}
                    previous={others.previous}
                    next={others.next}
                    visit={action.track('list')}
                />
            </section>
            <SetForm
                title={t('sets.create_title')}
                url="/starter-sets"
                method="post"
                initial={{ name: '', description: '', authors: [] }}
                candidates={candidates}
            />
        </>
    );
}

function Cards({ sets }: { sets: SetCard[] }) {
    const t = useT();

    return (
        <ul className="rows">
            {sets.map((set) => (
                <li key={set.id} className="row flex-wrap">
                    <div className="min-w-0 flex-1 basis-40">
                        <h3 className="font-semibold break-words">{set.name}</h3>
                        <p className="break-words">{set.description}</p>
                        {set.curator && <p className="muted">{t('sets.by', { name: set.curator.name })}</p>}
                        <p className="muted">{t('sets.authors_count', { count: set.authors })}</p>
                    </div>
                    <Link
                        href={`/starter-sets/${set.id}`}
                        className={buttonClass('secondary')}
                        aria-label={t('sets.open_label', { name: set.name })}
                    >
                        <AppIcon name="forward" />
                        {t('sets.open')}
                    </Link>
                </li>
            ))}
        </ul>
    );
}

StarterSets.layout = inFriends((_, t) => t('nav.starter_sets'));
