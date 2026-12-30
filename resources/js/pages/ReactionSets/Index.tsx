import { Link, useForm } from '@inertiajs/react';
import { useState } from 'react';

import { FormCard } from '../../components/Form';
import { AppIcon } from '../../components/AppIcon';
import { SetFields } from '../../components/reactions/SetFields';
import { Button, EmptyState } from '../../components/ui';
import { useT, type Key } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';
import type { SetCard } from '../../components/reactions/sets';

const request = () => `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`;

export default function ReactionSetList({
    sets,
    topics,
    kinds,
}: {
    sets: SetCard[];
    topics: string[];
    kinds: string[];
}) {
    const t = useT();
    // One name for one attempt, so that a repeated submit makes one set.
    const [token, setToken] = useState('');
    const form = useForm({
        name: '',
        section: '',
        post_types: [...kinds],
        allows_multiple: false,
    });

    return (
        <>
            <h1 className="title-page">{t('reaction_sets.title')}</h1>
            <p className="muted">{t('reaction_sets.intro')}</p>
            {sets.length === 0 ? (
                <EmptyState icon="react" title={t('reaction_sets.none_title')} text={t('reaction_sets.none_text')} />
            ) : (
                <section className="card-body" aria-labelledby="sets-list">
                    <h2 id="sets-list" className="title-card label-icon">
                        <AppIcon name="list" />
                        {t('reaction_sets.list')}
                    </h2>
                    <ul className="rows">
                        {sets.map((set) => (
                            <li key={set.id} className="flex flex-wrap items-center gap-2 py-2">
                                <Link href={`/reaction-sets/${set.id}`} className="link min-w-0 flex-1 break-words">
                                    {set.name}
                                </Link>
                                <span className="status status-quiet">
                                    {set.section ? t(`interest.${set.section}` as Key) : t('reaction_sets.any_section')}
                                </span>
                                <span className={`status ${set.published ? 'status-ok' : 'status-warn'}`}>
                                    {t(set.published ? 'reaction_sets.state_published' : 'reaction_sets.state_draft', {
                                        version: set.version,
                                    })}
                                </span>
                                {set.closed && (
                                    <span className="status status-quiet">{t('reaction_sets.state_closed')}</span>
                                )}
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            <FormCard
                title={t('reaction_sets.create_title')}
                onSubmit={() => {
                    const attempt = token || request();
                    setToken(attempt);
                    form.transform((data) => ({ ...data, client_token: attempt }));
                    form.post('/reaction-sets', { onSuccess: () => setToken('') });
                }}
            >
                <SetFields
                    data={form.data}
                    errors={form.errors}
                    topics={topics}
                    kinds={kinds}
                    onChange={(change) => form.setData((data) => ({ ...data, ...change }))}
                />
                <Button icon="create" busy={form.processing}>
                    {t('reaction_sets.create')}
                </Button>
            </FormCard>
        </>
    );
}

ReactionSetList.layout = inApp((_, t) => ({ title: t('reaction_sets.title') }));
