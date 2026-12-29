import { Link, router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { ConfirmDialog } from '../../components/Dialog';
import { Form } from '../../components/Form';
import { PersonRow } from '../../components/PersonRow';
import { SetForm } from '../../components/SetForm';
import { Button, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { FollowState, PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

export default function StarterSetShow({
    set,
    curator,
    authors,
    candidates,
    results,
}: {
    set: { id: number; name: string; description: string };
    /** Absent on one's own set. */
    curator: PersonSummary | null;
    authors: { person: PersonSummary; state: FollowState }[];
    candidates: PersonSummary[];
    /** How the last following of this set went. */
    results: { person: PersonSummary; result: 'followed' | 'requested' | 'already' | 'unavailable' }[] | null;
}) {
    const t = useT();
    const id = useId();
    const action = useAction();
    const me = usePage().props.user?.id;
    const errors = usePage().props.errors;
    const [excluded, setExcluded] = useState<number[]>([]);
    const [deleting, setDeleting] = useState(false);
    const others = authors.filter(({ person }) => person.id !== me);
    const own = curator === null;
    // Authors of one's own set who can no longer be picked stay in it while they are listed.
    const pickable = [
        ...candidates,
        ...others.map(({ person }) => person).filter((person) => !candidates.some((one) => one.id === person.id)),
    ];

    return (
        <>
            <p>
                <Link href="/starter-sets" className="link">
                    <AppIcon name="back" />
                    {t('sets.back')}
                </Link>
            </p>
            {results && (
                <section className="card-body form-stack" aria-labelledby={`${id}-results`} role="status">
                    <h2 id={`${id}-results`} className="title-card label-icon">
                        <AppIcon name="list-check" />
                        {t('sets.results')}
                    </h2>
                    <ul className="rows">
                        {results.map(({ person, result }) => (
                            <PersonRow key={person.id} person={person}>
                                <p className="muted">{t(`sets.result_${result}`)}</p>
                            </PersonRow>
                        ))}
                    </ul>
                </section>
            )}
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="star" />
                    {t('sets.preview')}
                </h2>
                <p className="break-words">{set.description}</p>
                {curator && <p className="muted">{t('sets.by', { name: curator.name })}</p>}
                {authors.length === 0 ? (
                    <p className="muted">{t('sets.no_authors')}</p>
                ) : (
                    <Form
                        title={t('sets.follow_title')}
                        level={3}
                        intro={<p className="muted">{t('sets.follow_intro')}</p>}
                        onSubmit={() =>
                            router.post(
                                `/starter-sets/${set.id}/follows`,
                                { exclude: excluded },
                                action.track('follow', { preserveScroll: true }),
                            )
                        }
                    >
                        <ul className="rows">
                            {authors.map(({ person, state }) => (
                                <PersonRow key={person.id} person={person}>
                                    {person.id === me ? (
                                        <p className="muted">{t('sets.that_is_you')}</p>
                                    ) : state === 'active' || state === 'pending' ? (
                                        <p className="muted">{t(`sets.state_${state}` as Key)}</p>
                                    ) : (
                                        <Checkbox
                                            label={t('sets.include')}
                                            aria-label={t('sets.include_label', { name: person.name })}
                                            checked={!excluded.includes(person.id)}
                                            onChange={(event) =>
                                                setExcluded(
                                                    event.target.checked
                                                        ? excluded.filter((one) => one !== person.id)
                                                        : [...excluded, person.id],
                                                )
                                            }
                                        />
                                    )}
                                </PersonRow>
                            ))}
                        </ul>
                        <ErrorText>{errors.follow}</ErrorText>
                        <Button icon="rss" busy={action.running === 'follow'}>
                            {t('sets.follow')}
                        </Button>
                    </Form>
                )}
            </section>
            {own && (
                <>
                    <SetForm
                        title={t('sets.edit_title')}
                        url={`/starter-sets/${set.id}`}
                        method="put"
                        initial={{
                            name: set.name,
                            description: set.description,
                            authors: authors.map(({ person }) => person.id),
                        }}
                        candidates={pickable}
                    />
                    <Button type="button" variant="danger" icon="delete" onClick={() => setDeleting(true)}>
                        {t('sets.delete')}
                    </Button>
                    <ConfirmDialog
                        open={deleting}
                        title={t('sets.delete_question', { name: set.name })}
                        text={t('sets.delete_text')}
                        confirmLabel={t('sets.delete')}
                        icon="delete"
                        busy={action.running === 'delete'}
                        onClose={() => setDeleting(false)}
                        onConfirm={() => router.delete(`/starter-sets/${set.id}`, action.track('delete'))}
                    />
                </>
            )}
        </>
    );
}

StarterSetShow.layout = inFriends<{ set: { name: string } }>(({ set }) => set.name);
