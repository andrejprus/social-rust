import { Link, router, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { CopyLink } from '../../components/CopyLink';
import { DeferredBlock } from '../../components/DeferredBlock';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { FormCard } from '../../components/Form';
import { GrowingList } from '../../components/GrowingList';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { PersonRow } from '../../components/PersonRow';
import { Button, buttonClass, EmptyState, Field } from '../../components/ui';
import { inApp } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary } from '../../types';

interface Reason {
    kind: 'mutual' | 'city' | 'institution' | 'work' | 'interests' | 'language' | 'profession';
    count: number;
    values: string[];
}

type Suggestion = PersonSummary & { reasons: Reason[] };

interface Filters {
    q: string;
    city: string;
    region: string;
    institution: string;
    faculty: string;
    year_from: string;
    year_to: string;
    language: string;
    circle: string;
    reach: string;
    friends: string;
}

export default function PeopleIndex({
    results,
    found,
    searched,
    latin,
    filters,
    circles,
    languages,
    handle,
    suggestions,
    suggestionsPossible,
}: {
    suggestions?: { data: Suggestion[] };
    suggestionsPossible: boolean;
    /** Absent where reading it failed. */
    results?: { data: PersonSummary[] };
    found: { count: number; few: boolean };
    searched: boolean;
    latin: string | null;
    filters: Filters;
    circles: CircleSummary[];
    languages: string[];
    handle: string | null;
}) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    // Kept under a name, so that what was typed is there on the way back.
    const search = useForm('people-search', { q: filters.q });
    const address = useForm('people-link', { address: '' });

    const visit = (values: FilterValues) =>
        router.get(
            '/people',
            filled(values),
            action.track('list', {
                only: ['results', 'found', 'searched', 'latin', 'filters'],
                reset: ['results'],
                preserveScroll: true,
                preserveState: true,
            }),
        );
    const any = { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const };
    const fields: FilterField[] = [
        { name: 'city', label: t('people.filter_city'), icon: 'map-pin', text: true },
        { name: 'region', label: t('people.filter_region'), icon: 'map-pin', text: true },
        { name: 'institution', label: t('people.filter_institution'), icon: 'school', text: true },
        { name: 'faculty', label: t('people.filter_faculty'), icon: 'learning', text: true },
        { name: 'year_from', label: t('people.filter_year_from'), icon: 'calendar', text: true },
        { name: 'year_to', label: t('people.filter_year_to'), icon: 'calendar', text: true },
        {
            name: 'language',
            label: t('people.filter_language'),
            icon: 'language',
            options: [
                any,
                ...languages.map((code) => ({
                    value: code,
                    label: t(`language.${code}` as Key),
                    icon: 'language' as const,
                })),
            ],
        },
        ...(circles.length > 0
            ? [
                  {
                      name: 'circle',
                      label: t('people.filter_circle'),
                      icon: 'circles' as const,
                      options: [
                          any,
                          ...circles.map((circle) => ({
                              value: String(circle.id),
                              label: circle.name,
                              icon: 'circles' as const,
                          })),
                      ],
                  },
              ]
            : []),
        {
            name: 'reach',
            label: t('people.filter_reach'),
            icon: 'friends',
            options: [any, { value: 'second', label: t('people.reach_second'), icon: 'friends' }],
        },
        {
            name: 'friends',
            label: t('people.filter_friends'),
            icon: 'hide',
            options: [any, { value: 'hide', label: t('people.friends_hide'), icon: 'hide' }],
        },
    ];
    const values = { ...filters } as unknown as FilterValues;

    return (
        <>
            <h1 className="title-page">{t('people.title')}</h1>
            <FormCard
                title={t('people.search_title')}
                icon="user-search"
                role="search"
                method="get"
                action="/people"
                intro={<p className="muted">{t('people.name_hint')}</p>}
                onSubmit={() => visit({ ...values, q: search.data.q })}
            >
                <Field
                    label={t('people.name')}
                    name="q"
                    icon="search"
                    type="search"
                    autoComplete="off"
                    maxLength={100}
                    value={search.data.q}
                    onChange={(event) => search.setData('q', event.target.value)}
                />
                <Button icon="search" busy={action.running === 'list'}>
                    {t('people.search')}
                </Button>
            </FormCard>

            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {t('people.results_title')}
                </h2>
                <FilterPanel
                    fields={fields}
                    value={values}
                    busy={action.running === 'list'}
                    status={(chosen) => (
                        <LiveCount url="/people/count" values={{ ...chosen, q: filters.q }} few={t('people.few')} />
                    )}
                    onApply={(chosen) => visit({ ...chosen, q: filters.q })}
                />
                {latin && <p className="muted">{t('people.latin', { text: latin })}</p>}
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : (
                    searched && (
                        <>
                            {(found.few || found.count > 0) && (
                                <p role="status" className="muted">
                                    {found.few ? t('people.few') : t('people.found', { count: found.count })}
                                </p>
                            )}
                            <GrowingList
                                name="results"
                                items={results?.data}
                                empty={
                                    <EmptyState
                                        icon="user-search"
                                        title={t('people.empty_title')}
                                        text={t('people.empty_text')}
                                    />
                                }
                            >
                                {(people) => (
                                    <ul className="rows">
                                        {people.map((person) => (
                                            <PersonRow
                                                key={person.id}
                                                person={person}
                                                actions={
                                                    <Link
                                                        href={`/u/${person.handle}`}
                                                        className={buttonClass('secondary')}
                                                        aria-label={t('people.view_label', { name: person.name })}
                                                    >
                                                        <AppIcon name="user" />
                                                        {t('people.view')}
                                                    </Link>
                                                }
                                            />
                                        ))}
                                    </ul>
                                )}
                            </GrowingList>
                        </>
                    )
                )}
                {searched && !found.few && found.count === 0 && handle && (
                    <>
                        <p className="muted">{t('people.invite')}</p>
                        <Link href="/invitations" className={buttonClass('secondary')}>
                            <AppIcon name="send" />
                            {t('invite.new')}
                        </Link>
                        <CopyLink path={`/u/${handle}`} />
                    </>
                )}
            </section>

            <Suggested suggestions={suggestions} possible={suggestionsPossible} />

            <FormCard
                title={t('people.open_title')}
                intro={<p className="muted">{t('people.open_text')}</p>}
                onSubmit={() => address.post('/people/link', { preserveScroll: true })}
            >
                <Field
                    label={t('people.address')}
                    name="address"
                    icon="link"
                    autoComplete="off"
                    maxLength={300}
                    value={address.data.address}
                    onChange={(event) => address.setData('address', event.target.value)}
                    error={address.errors.address}
                />
                <Button variant="secondary" icon="expand" busy={address.processing}>
                    {t('people.open')}
                </Button>
            </FormCard>
        </>
    );
}

const reasonIcons = {
    mutual: 'friends',
    city: 'map-pin',
    institution: 'school',
    work: 'briefcase',
    interests: 'tags',
    language: 'language',
    profession: 'briefcase',
} as const;

function Suggested({ suggestions, possible }: { suggestions?: { data: Suggestion[] }; possible: boolean }) {
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const again = { only: ['suggestions'], reset: ['suggestions'], preserveScroll: true, preserveState: true };
    const detail = ({ kind, count, values }: Reason) => {
        if (kind === 'mutual') return t('people.reason_mutual', { count });
        if (kind === 'profession') return t('people.reason_profession');
        const named =
            kind === 'interests'
                ? values.map((key) => t(`interest.${key}` as Key))
                : kind === 'language'
                  ? values.map((code) => t(`language.${code}` as Key))
                  : values;

        return t(`people.reason_${kind}` as Key, { names: named.join(', ') });
    };

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card label-icon">
                <AppIcon name="user-plus" />
                {t('people.suggestions_title')}
            </h2>
            {!possible ? (
                <p className="muted">{t('people.suggestions_no_birth_date')}</p>
            ) : (
                <>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="refresh"
                        busy={action.running === 'refresh'}
                        onClick={() => router.post('/people/suggestions', {}, action.track('refresh', again))}
                    >
                        {t('people.suggestions_refresh')}
                    </Button>
                    <DeferredBlock name="suggestions">
                        {() =>
                            action.running === 'refresh' ? (
                                <Skeleton shape="list" />
                            ) : (
                                <GrowingList
                                    name="suggestions"
                                    items={suggestions?.data}
                                    empty={
                                        <EmptyState
                                            icon="user-plus"
                                            title={t('people.suggestions_empty_title')}
                                            text={t('people.suggestions_empty_text')}
                                        />
                                    }
                                >
                                    {(people) => (
                                        <ul className="rows">
                                            {people.map((person) => (
                                                <PersonRow
                                                    key={person.id}
                                                    person={person}
                                                    actions={(['hide', 'pause'] as const).map((choice) => (
                                                        <Button
                                                            key={choice}
                                                            type="button"
                                                            variant="secondary"
                                                            icon={choice === 'hide' ? 'hide' : 'calendar'}
                                                            busy={action.running === `${choice}:${person.id}`}
                                                            aria-label={t(`people.${choice}_label`, {
                                                                name: person.name,
                                                            })}
                                                            onClick={() =>
                                                                router.put(
                                                                    `/people/suggestions/${person.id}/${choice}`,
                                                                    {},
                                                                    action.track(`${choice}:${person.id}`, again),
                                                                )
                                                            }
                                                        >
                                                            {t(`people.${choice}`)}
                                                        </Button>
                                                    ))}
                                                >
                                                    <ul className="muted">
                                                        {person.reasons.map((reason) => (
                                                            <li key={reason.kind} className="label-icon">
                                                                <AppIcon name={reasonIcons[reason.kind]} />
                                                                <span className="break-words">{detail(reason)}</span>
                                                            </li>
                                                        ))}
                                                    </ul>
                                                </PersonRow>
                                            ))}
                                        </ul>
                                    )}
                                </GrowingList>
                            )
                        }
                    </DeferredBlock>
                </>
            )}
        </section>
    );
}

PeopleIndex.layout = inApp((_, t) => ({ title: t('people.title') }));
