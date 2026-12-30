import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { addMonths } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { toast } from '../../lib/toast';
import { AppIcon } from '../AppIcon';
import { Checkbox } from '../Choice';
import { ConfirmDialog } from '../Dialog';
import { PersonRow } from '../PersonRow';
import { SortableList } from '../SortableList';
import { Button, ErrorText } from '../ui';
import { When } from '../When';
import { MuteList } from './Mutes';
import { CHANGED_SOURCES, type MuteTarget, type Source } from './sources';

/** The favourite authors, in the order they are raised in. */
export function Favourites({ people }: { people: Source[] }) {
    const t = useT();
    const action = useAction<'order'>();
    const { errors } = usePage().props;
    const faves = people.filter((source) => source.faveRank > 0).sort((a, b) => a.faveRank - b.faveRank);

    return (
        <section className="card-body form-stack" aria-labelledby="faves">
            <h2 id="faves" className="title-card label-icon">
                <AppIcon name="star" />
                {t('feed.favourites')}
            </h2>
            <p className="muted">{t('feed.favourites_text')}</p>
            <ErrorText>{errors.authors}</ErrorText>
            {faves.length === 0 ? (
                <p className="muted">{t('feed.no_favourites')}</p>
            ) : (
                <SortableList
                    label={t('feed.favourites')}
                    items={faves}
                    keyOf={(source) => String(source.person.id)}
                    nameOf={(source) => source.person.name}
                    disabled={action.running !== null}
                    onReorder={(ordered) =>
                        saveFaves(
                            ordered.map((source) => source.person.id),
                            action.track('order', { preserveScroll: true, preserveState: true }),
                        )
                    }
                >
                    {(source) => <p className="font-semibold break-words">{source.person.name}</p>}
                </SortableList>
            )}
        </section>
    );
}

function saveFaves(authors: number[], options: Parameters<typeof router.put>[2]) {
    router
        .optimistic<{ people: Source[] }>((props) => ({
            people: props.people.map((source) => ({ ...source, faveRank: authors.indexOf(source.person.id) + 1 })),
        }))
        .put('/feed/faves', { authors }, options);
}

/** Everybody the feed draws from, with what can be changed about each. */
export function PeopleSources({
    people,
    follows,
    onMute,
}: {
    people: Source[];
    follows: boolean;
    onMute: (target: MuteTarget) => void;
}) {
    const t = useT();
    const action = useAction<string>();
    const [chosen, setChosen] = useState<number[]>([]);
    const [confirming, setConfirming] = useState(false);
    const followed = people.filter((source) => source.following);
    const picked = chosen.filter((id) => followed.some((source) => source.person.id === id));
    const faves = people
        .filter((source) => source.faveRank > 0)
        .sort((a, b) => a.faveRank - b.faveRank)
        .map((source) => source.person.id);

    return (
        <section className="card-body form-stack" aria-labelledby="people">
            <h2 id="people" className="title-card label-icon">
                <AppIcon name="friends" />
                {t('feed.people')}
            </h2>
            {people.length === 0 ? (
                <p className="muted">{t('feed.no_people')}</p>
            ) : (
                <ul className="rows">
                    {people.map((source) => {
                        const { person } = source;
                        const fave = source.faveRank > 0;

                        return (
                            <PersonRow
                                key={person.id}
                                person={person}
                                actions={
                                    <>
                                        {follows && source.following && (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="star"
                                                busy={action.running === `fave-${person.id}`}
                                                aria-pressed={fave}
                                                aria-label={t('feed.favourite_label', { name: person.name })}
                                                onClick={() =>
                                                    saveFaves(
                                                        fave
                                                            ? faves.filter((id) => id !== person.id)
                                                            : [...faves, person.id],
                                                        action.track(`fave-${person.id}`, {
                                                            preserveScroll: true,
                                                            preserveState: true,
                                                        }),
                                                    )
                                                }
                                            >
                                                {t('feed.favourite')}
                                            </Button>
                                        )}
                                        {source.paused && (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="reveal"
                                                busy={action.running === `resume-${person.id}`}
                                                aria-label={t('feed.resume_label', { name: person.name })}
                                                onClick={() =>
                                                    router
                                                        .optimistic<{ people: Source[] }>((props) => ({
                                                            people: props.people.map((one) =>
                                                                one.person.id === person.id
                                                                    ? { ...one, paused: false }
                                                                    : one,
                                                            ),
                                                        }))
                                                        .delete(
                                                            `/following/${person.id}/pause`,
                                                            action.track(`resume-${person.id}`, {
                                                                only: CHANGED_SOURCES,
                                                                preserveScroll: true,
                                                                preserveState: true,
                                                                onError: () => toast('follow.failed', 'error'),
                                                            }),
                                                        )
                                                }
                                            >
                                                {t('feed.show_again')}
                                            </Button>
                                        )}
                                        {source.paused && source.pausedUntil && (
                                            <Button
                                                type="button"
                                                variant="secondary"
                                                icon="clock"
                                                busy={action.running === `extend-${person.id}`}
                                                aria-label={t('feed.extend_pause_label', { name: person.name })}
                                                onClick={() =>
                                                    router.put(
                                                        `/following/${person.id}/pause`,
                                                        { until: addMonths(source.pausedUntil!, 1) },
                                                        action.track(`extend-${person.id}`, {
                                                            only: CHANGED_SOURCES,
                                                            preserveScroll: true,
                                                            preserveState: true,
                                                        }),
                                                    )
                                                }
                                            >
                                                {t('feed.extend')}
                                            </Button>
                                        )}
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            icon="hide"
                                            aria-label={t('feed.hide_source', { name: person.name })}
                                            onClick={() =>
                                                onMute({ kind: 'author', key: String(person.id), name: person.name })
                                            }
                                        >
                                            {t('feed.hide')}
                                        </Button>
                                    </>
                                }
                            >
                                <ul className="chips">
                                    {source.friend && (
                                        <li className="status status-quiet">
                                            <AppIcon name="friends" />
                                            {t('feed.friend')}
                                        </li>
                                    )}
                                    {source.following && (
                                        <li className="status status-quiet">
                                            <AppIcon name="rss" />
                                            {t('feed.following')}
                                        </li>
                                    )}
                                    {source.paused && (
                                        <li className="status status-warn">
                                            <AppIcon name="hide" />
                                            {source.pausedUntil ? (
                                                <When text="feed.paused_until" at={source.pausedUntil} day />
                                            ) : (
                                                t('feed.paused')
                                            )}
                                        </li>
                                    )}
                                </ul>
                                <MuteList mutes={source.mutes} name={person.name} />
                                {source.following && (
                                    <Checkbox
                                        label={t('feed.select_label', { name: person.name })}
                                        icon="list-check"
                                        checked={picked.includes(person.id)}
                                        onChange={(event) =>
                                            setChosen(
                                                event.target.checked
                                                    ? [...picked, person.id]
                                                    : picked.filter((id) => id !== person.id),
                                            )
                                        }
                                    />
                                )}
                            </PersonRow>
                        );
                    })}
                </ul>
            )}
            {followed.length > 0 && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="delete"
                    disabled={picked.length === 0}
                    onClick={() => setConfirming(true)}
                >
                    {t('feed.unfollow_selected', { count: picked.length })}
                </Button>
            )}
            <ConfirmDialog
                open={confirming}
                title={t('feed.unfollow_title')}
                text={t('feed.unfollow_text', { count: picked.length })}
                confirmLabel={t('follow.unfollow')}
                icon="delete"
                busy={action.running === 'bulk'}
                onConfirm={() =>
                    router.delete('/feed/sources', {
                        ...action.track('bulk', {
                            only: CHANGED_SOURCES,
                            preserveScroll: true,
                            preserveState: true,
                            onSuccess: () => {
                                setChosen([]);
                                setConfirming(false);
                            },
                        }),
                        data: { authors: picked },
                    })
                }
                onClose={() => setConfirming(false)}
            />
        </section>
    );
}
