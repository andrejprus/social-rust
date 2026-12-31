import { Deferred, router } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { AppIcon, type IconName } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Form } from '../Form';
import { Skeleton } from '../Loading';
import { Select } from '../Select';
import { ErrorState } from '../States';
import { Button } from '../ui';
import { When } from '../When';
import { CHANGED_SOURCES, type Addition, type Source, type SourceAudit, type SourceComparison } from './sources';

function unfollow(authors: number[], options: Parameters<typeof router.delete>[1]) {
    router.delete('/feed/sources', { ...options, data: { authors } });
}

/** What may be worth clearing out: silent, unseen, doubled and unreadable sources. */
export function Review({ audit }: { audit?: SourceAudit }) {
    const t = useT();
    const action = useAction<number>();
    const retry = useAction<'retry'>();
    const stop = (id: number, name: string) => (
        <Button
            type="button"
            variant="secondary"
            icon="forbidden"
            busy={action.running === id}
            aria-label={t('feed.unfollow_label', { name })}
            onClick={() =>
                unfollow([id], action.track(id, { only: CHANGED_SOURCES, preserveScroll: true, preserveState: true }))
            }
        >
            {t('follow.unfollow')}
        </Button>
    );

    return (
        <section className="card-body form-stack" aria-labelledby="review">
            <h2 id="review" className="title-card label-icon">
                <AppIcon name="list-check" />
                {t('feed.review')}
            </h2>
            <Deferred
                data="audit"
                fallback={<Skeleton shape="list" />}
                rescue={
                    <ErrorState
                        text={t('feed.review_failed')}
                        busy={retry.running === 'retry'}
                        onRetry={() => router.reload(retry.track('retry', { only: ['audit'] }))}
                    />
                }
            >
                {audit && (
                    <>
                        <Group title={t('feed.silent')} icon="clock" empty={audit.silent.length === 0}>
                            {audit.silent.map(({ person, following, lastPostAt }) => (
                                <li key={person.id} className="row flex-wrap">
                                    <Name person={person}>
                                        <p className="muted">
                                            {lastPostAt ? (
                                                <When text="feed.last_post" at={lastPostAt} />
                                            ) : (
                                                t('feed.no_posts_seen')
                                            )}
                                        </p>
                                    </Name>
                                    {following && stop(person.id, person.name)}
                                </li>
                            ))}
                        </Group>
                        <Group title={t('feed.unseen')} icon="hide" empty={audit.unseen.length === 0}>
                            {audit.unseen.map(({ person, following }) => (
                                <li key={person.id} className="row flex-wrap">
                                    <Name person={person} />
                                    {following && stop(person.id, person.name)}
                                </li>
                            ))}
                        </Group>
                        <Group title={t('feed.duplicates')} icon="copy" empty={audit.duplicates.length === 0}>
                            {audit.duplicates.map(({ first, second, shared }) => (
                                <li key={`${first.id}-${second.id}`} className="row flex-wrap">
                                    <p className="min-w-0 flex-1 break-words">
                                        {t('feed.shared_links', {
                                            first: first.name,
                                            second: second.name,
                                            count: shared,
                                        })}
                                    </p>
                                    {stop(second.id, second.name)}
                                </li>
                            ))}
                        </Group>
                        <Group title={t('feed.lost')} icon="lock" empty={audit.lost.length === 0}>
                            {audit.lost.map((entry) => (
                                <li key={entry.author} className="row flex-wrap">
                                    <p className="min-w-0 flex-1">
                                        {entry.since ? (
                                            <When text="feed.lost_since" at={entry.since} />
                                        ) : (
                                            t('feed.lost_one')
                                        )}
                                    </p>
                                    {stop(entry.author, t('feed.lost_one'))}
                                </li>
                            ))}
                        </Group>
                    </>
                )}
            </Deferred>
        </section>
    );
}

function Name({ person, children }: { person: PersonSummary; children?: ReactNode }) {
    return (
        <div className="min-w-0 flex-1 basis-40">
            <p className="font-semibold break-words">{person.name}</p>
            {children}
        </div>
    );
}

function Group({
    title,
    icon,
    empty,
    children,
}: {
    title: string;
    icon: IconName;
    empty: boolean;
    children: ReactNode;
}) {
    const t = useT();

    return (
        <div>
            <h3 className="label label-icon">
                <AppIcon name={icon} />
                {title}
            </h3>
            {empty ? <p className="muted">{t('feed.nothing_here')}</p> : <ul className="rows">{children}</ul>}
        </div>
    );
}

/** How often two sources wrote, week by week. */
export function Compare({ people, found }: { people: Source[]; found: SourceComparison | null }) {
    const t = useT();
    const action = useAction<'compare'>();
    const [first, setFirst] = useState(found ? String(found.first.id) : '');
    const [second, setSecond] = useState(found ? String(found.second.id) : '');
    const options = people.map((source) => ({
        value: String(source.person.id),
        label: source.person.name,
        icon: 'user' as const,
    }));

    if (people.length < 2) return null;

    return (
        <section className="card-body form-stack">
            <Form
                title={t('feed.compare')}
                method="get"
                action="/feed/sources"
                icon="compare"
                onSubmit={() =>
                    first &&
                    second &&
                    router.get(
                        '/feed/sources',
                        { first, second },
                        action.track('compare', { only: ['comparison'], preserveState: true, preserveScroll: true }),
                    )
                }
            >
                <Select
                    label={t('feed.first_author')}
                    icon="user"
                    value={first}
                    options={options}
                    onChange={setFirst}
                />
                <Select
                    label={t('feed.second_author')}
                    icon="user"
                    value={second}
                    options={options}
                    onChange={setSecond}
                />
                <Button icon="compare" busy={action.running === 'compare'} disabled={!first || !second}>
                    {t('feed.compare_them')}
                </Button>
            </Form>
            {action.running === 'compare' && <Skeleton shape="list" />}
            {action.running !== 'compare' && found && (
                <table className="feed-table">
                    <caption className="sr-only">{t('feed.compare')}</caption>
                    <thead>
                        <tr>
                            <th scope="col">{t('feed.week_from')}</th>
                            <th scope="col">{found.first.name}</th>
                            <th scope="col">{found.second.name}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {found.weeks.map((week) => (
                            <tr key={week.from}>
                                <th scope="row">
                                    <When text="feed.week_of" at={week.from} day />
                                </th>
                                <td>{week.first}</td>
                                <td>{week.second}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            )}
        </section>
    );
}

/** What was added lately from a suggestion or a set, to take back in one go. */
export function Accidental({ added }: { added: Addition[] }) {
    const t = useT();
    const action = useAction<'undo'>();
    const [confirming, setConfirming] = useState(false);

    if (added.length === 0) return null;

    return (
        <section className="card-body form-stack" aria-labelledby="accidental">
            <h2 id="accidental" className="title-card label-icon">
                <AppIcon name="undo" />
                {t('feed.accidental')}
            </h2>
            <p className="muted">{t('feed.accidental_text')}</p>
            <ul className="chips">
                {added.map((entry) => (
                    <li key={entry.person?.id ?? entry.topic} className="status status-quiet">
                        <AppIcon name={entry.topic ? 'list' : 'user'} />
                        {entry.topic ? t(`interest.${entry.topic}` as Key) : entry.person?.name}
                    </li>
                ))}
            </ul>
            <Button type="button" variant="secondary" icon="undo" onClick={() => setConfirming(true)}>
                {t('feed.undo_additions')}
            </Button>
            <ConfirmDialog
                open={confirming}
                title={t('feed.undo_title')}
                text={t('feed.unfollow_text', { count: added.length })}
                confirmLabel={t('feed.undo_additions')}
                icon="undo"
                busy={action.running === 'undo'}
                onConfirm={() =>
                    router.delete(
                        '/feed/sources/accidental',
                        action.track('undo', {
                            only: CHANGED_SOURCES,
                            preserveScroll: true,
                            onSuccess: () => setConfirming(false),
                        }),
                    )
                }
                onClose={() => setConfirming(false)}
            />
        </section>
    );
}
