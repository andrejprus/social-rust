import { Link, router } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { Pager } from '../../components/Pager';
import { PersonRow } from '../../components/PersonRow';
import { PresenceMark, presenceIcons } from '../../components/PresenceMark';
import { buttonClass, EmptyState } from '../../components/ui';
import { inFriends } from '../../layouts/frames';
import { useT } from '../../lib/i18n';
import type { PresenceState, PresenceStatus } from '../../lib/presence';
import type { PersonSummary } from '../../types';

const states: PresenceState[] = ['online', 'busy', 'away', 'offline', 'unknown'];

export default function FriendsPresence({
    people,
    total,
    more,
    counts,
    filters,
    previous,
    next,
}: {
    people: { person: PersonSummary; status: PresenceStatus | null }[];
    total: number;
    /** The most friends looked at, where there are more. */
    more: number | null;
    counts: Record<PresenceState, number>;
    filters: { state: string };
    previous: string | null;
    next: string | null;
}) {
    const t = useT();
    const fields: FilterField[] = [
        {
            name: 'state',
            label: t('presence.filter_state'),
            icon: 'circle-dot',
            options: states.map((state) => ({
                value: state,
                label: `${t(`presence.state_${state}`)} (${counts[state]})`,
                icon: presenceIcons[state],
            })),
        },
    ];
    const apply = (values: FilterValues) =>
        router.get('/friends/presence', values.state ? { state: values.state } : {}, { preserveState: true });

    return (
        <>
            <p className="muted">{t('presence.friends_intro')}</p>
            <Link href="/settings/presence" className={buttonClass('secondary')}>
                <AppIcon name="settings" />
                {t('presence.settings_title')}
            </Link>
            {total > 0 && (
                <FilterPanel
                    fields={fields}
                    value={{ state: filters.state }}
                    total={total}
                    count={(values) => (values.state ? (counts[values.state as PresenceState] ?? 0) : total)}
                    onApply={apply}
                />
            )}
            {people.length === 0 ? (
                <EmptyState
                    icon="circle-dot"
                    title={t(total === 0 ? 'presence.no_friends' : 'presence.nobody')}
                    text={t(total === 0 ? 'presence.no_friends_text' : 'presence.nobody_text')}
                />
            ) : (
                <ul className="card-body">
                    {people.map(({ person, status }) => (
                        <PersonRow key={person.id} person={person}>
                            <PresenceMark id={person.id} initial={status} />
                        </PersonRow>
                    ))}
                </ul>
            )}
            {more && <p className="muted">{t('presence.first_friends', { count: more })}</p>}
            <Pager label={t('presence.friends_title')} previous={previous} next={next} />
        </>
    );
}

FriendsPresence.layout = inFriends((_, t) => t('presence.friends_title'));
