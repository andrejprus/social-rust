import { useEffect, useRef, useState } from 'react';

import { useT } from '../../../lib/i18n';
import { AppIcon } from '../../AppIcon';
import { Pending } from '../../Loading';
import { Avatar } from '../../ui';

export interface Suggestion {
    id: number;
    name: string;
    handle: string;
    avatarUrl: string | null;
    kind: 'person';
}

/** The pause in typing after which names are asked for. */
const PAUSE = 150;

/**
 * Names offered while an "@name" is typed. The focus stays in the text: arrows choose, Enter
 * or Tab take the name, Escape closes.
 */
export function MentionSuggest({
    id,
    query,
    keys,
    onPick,
    onClose,
    onHighlight,
}: {
    id: string;
    query: string;
    /** Set to the handler of the keys pressed in the text; it says whether it took one. */
    keys: React.RefObject<((key: string) => boolean) | null>;
    onPick: (person: Suggestion) => void;
    onClose: () => void;
    onHighlight: (option: string | null) => void;
}) {
    const t = useT();
    const [answer, setAnswer] = useState<{ asked: string; people: Suggestion[] } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);
    const [active, setActive] = useState(0);

    useEffect(() => {
        const abort = new AbortController();
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        const timer = window.setTimeout(() => {
            fetch(`/posts/mentions/suggest?q=${encodeURIComponent(query)}`, {
                headers: { Accept: 'application/json' },
                credentials: 'same-origin',
                signal: abort.signal,
            })
                .then((response) => (response.ok ? response.json() : Promise.reject(response)))
                .then(({ people }: { people: Suggestion[] }) => {
                    setAnswer({ asked: query, people });
                    setActive(0);
                })
                .catch(() => {
                    if (!abort.signal.aborted) setAnswer('failed');
                });
        }, PAUSE);

        return () => {
            window.clearTimeout(timer);
            abort.abort();
        };
    }, [query, attempt]);

    const failed = answer === 'failed';
    const fresh = answer !== null && answer !== 'failed' && answer.asked === query;
    const people = fresh ? answer.people : [];
    const chosen = people[Math.min(active, people.length - 1)];

    const latest = useRef({ people, chosen, onPick, onClose });
    latest.current = { people, chosen, onPick, onClose };
    useEffect(() => {
        keys.current = (key) => {
            const { people: found, chosen: person, onPick: pick, onClose: close } = latest.current;
            if (key === 'Escape') {
                close();

                return true;
            }
            if (found.length === 0) return false;
            if (key === 'ArrowDown' || key === 'ArrowUp') {
                setActive((at) => (at + (key === 'ArrowDown' ? 1 : found.length - 1)) % found.length);

                return true;
            }
            if (key === 'Enter' || key === 'Tab') {
                pick(person);

                return true;
            }

            return false;
        };

        return () => {
            keys.current = null;
        };
    }, [keys]);

    const highlighted = chosen ? `${id}-${chosen.id}` : null;
    useEffect(() => {
        onHighlight(highlighted);

        return () => onHighlight(null);
    }, [highlighted]);

    return (
        <div className="mention-suggest">
            <Pending
                busy={!failed && !fresh}
                label={t('posts.mention_searching')}
                error={failed ? t('posts.mention_failed') : undefined}
                onRetry={() => setAttempt((tries) => tries + 1)}
            >
                {fresh && people.length === 0 && (
                    <p role="status" className="muted">
                        {t(query ? 'posts.mention_none' : 'posts.mention_start')}
                    </p>
                )}
            </Pending>
            {people.length > 0 && (
                <ul id={id} role="listbox" aria-label={t('posts.mention_suggestions')}>
                    {people.map((person) => (
                        <li
                            key={person.id}
                            id={`${id}-${person.id}`}
                            role="option"
                            aria-selected={person === chosen}
                            className="mention-option"
                            // The caret stays where the name goes.
                            onMouseDown={(event) => event.preventDefault()}
                            onClick={() => onPick(person)}
                        >
                            <Avatar user={person} className="avatar-small" />
                            <span className="min-w-0 flex-1">
                                <span className="block font-semibold break-words">{person.name}</span>
                                <span className="muted block break-words">@{person.handle}</span>
                            </span>
                            <span className="status status-quiet">
                                <AppIcon name="user" />
                                {t('posts.mention_person')}
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </div>
    );
}
