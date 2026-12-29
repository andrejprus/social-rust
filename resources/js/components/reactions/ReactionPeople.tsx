import { Link } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { useT } from '../../lib/i18n';
import { getJson } from '../../lib/send';
import { AppIcon } from '../AppIcon';
import { Dialog } from '../Dialog';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Avatar, Button, Field } from '../ui';
import type { ReactionCount, ReactionKey } from './types';

export interface Reactor {
    name: string;
    handle: string | null;
    avatarUrl: string | null;
    keys: string[];
    friend: boolean;
    own: boolean;
}

interface Listed {
    items: Reactor[];
    next: number | null;
    unnamed: number | null;
    hidden: 'vote' | null;
}

/** How long typing rests before the names are asked for. */
const REST_MS = 300;

/** Who reacted, as far as each of them lets the reader know it. */
export function ReactionPeople({
    address,
    filter,
    counts,
    onFilter,
    onClose,
}: {
    address: string;
    /** The sign asked about, empty for all, nothing while closed. */
    filter: string | null;
    counts: ReactionCount[] | null;
    onFilter: (key: string) => void;
    onClose: () => void;
}) {
    const t = useT();

    return (
        <Dialog open={filter !== null} title={t('reactions.people_title')} icon="friends" onClose={onClose}>
            <People address={address} filter={filter ?? ''} counts={counts} onFilter={onFilter} />
        </Dialog>
    );
}

function People({
    address,
    filter,
    counts,
    onFilter,
}: {
    address: string;
    filter: string;
    counts: ReactionCount[] | null;
    onFilter: (key: string) => void;
}) {
    const t = useT();
    const [query, setQuery] = useState('');
    const [listed, setListed] = useState<Listed | null>(null);
    const [busy, setBusy] = useState(true);
    const [failed, setFailed] = useState(false);
    const latest = useRef(0);
    const label = (key: string) => t(`reactions.${key}` as 'reactions.like');

    const load = useCallback(
        async (from: number) => {
            const turn = ++latest.current;
            setBusy(true);
            setFailed(false);
            const asked = new URLSearchParams({ key: filter, q: query, from: String(from) });
            const answer = await getJson<Listed>(`${address}/people?${asked}`).catch(() => null);
            // Only the latest question is answered; an older one would list other people.
            if (turn !== latest.current) return;
            setBusy(false);
            if (answer?.status !== 200 || !answer.data) {
                setFailed(true);

                return;
            }
            const data = answer.data;
            setListed((held) => (from > 0 && held ? { ...data, items: [...held.items, ...data.items] } : data));
        },
        [address, filter, query],
    );

    useEffect(() => {
        const timer = setTimeout(() => void load(0), query ? REST_MS : 0);

        return () => clearTimeout(timer);
    }, [load, query]);

    return (
        <div className="form-stack">
            {counts && counts.length > 0 && (
                <div className="flex flex-wrap gap-2" role="group" aria-label={t('reactions.filter')}>
                    <button
                        type="button"
                        className="reaction"
                        aria-pressed={filter === ''}
                        onClick={() => onFilter('')}
                    >
                        <AppIcon name="list" />
                        {t('reactions.all')}
                    </button>
                    {counts.map((entry) => (
                        <button
                            key={entry.key}
                            type="button"
                            className="reaction"
                            aria-pressed={filter === entry.key}
                            onClick={() => onFilter(entry.key)}
                        >
                            <AppIcon name={entry.key as ReactionKey} />
                            {label(entry.key)} {entry.count}
                        </button>
                    ))}
                </div>
            )}
            <Field
                label={t('reactions.find')}
                icon="search"
                value={query}
                maxLength={60}
                onChange={(event) => setQuery(event.target.value)}
            />
            {failed && <ErrorState text={t('reactions.people_failed')} onRetry={() => void load(0)} />}
            {listed?.hidden === 'vote' && <p className="muted">{t('reactions.after_vote')}</p>}
            {listed && !listed.hidden && (
                <ul className="rows">
                    {listed.items.map((person, index) => (
                        <li key={person.handle ?? `${person.name}-${index}`} className="flex items-center gap-2 py-2">
                            <Avatar user={person} className="avatar-small" />
                            <span className="min-w-0 flex-1 break-words">
                                {person.handle ? (
                                    <Link href={`/u/${person.handle}`} className="link">
                                        {person.name}
                                    </Link>
                                ) : (
                                    person.name
                                )}{' '}
                                {person.own && <span className="status status-quiet">{t('comments.you')}</span>}
                                {person.friend && <span className="status status-quiet">{t('reactions.friend')}</span>}
                            </span>
                            <span className="flex gap-1">
                                {person.keys.map((key) => (
                                    <span key={key}>
                                        <AppIcon name={key as ReactionKey} />
                                        <span className="sr-only">{label(key)}</span>
                                    </span>
                                ))}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
            {busy && <Skeleton shape="list" />}
            {listed && !listed.hidden && !busy && listed.items.length === 0 && (
                <p className="muted">{t(query ? 'reactions.nobody_found' : 'reactions.nobody_named')}</p>
            )}
            {listed?.unnamed ? <p className="muted">{t('reactions.unnamed', { count: listed.unnamed })}</p> : null}
            {listed?.next != null && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="expand"
                    busy={busy}
                    onClick={() => void load(listed.next!)}
                >
                    {t('reactions.more_people')}
                </Button>
            )}
        </div>
    );
}
