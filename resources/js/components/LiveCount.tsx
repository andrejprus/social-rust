import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import type { FilterValues } from './FilterPanel';
import { Pending } from './Loading';
import { useLookup } from '../lib/lookup';

/**
 * The filters that are set, as they go into an address. Days are cut where the reader sees
 * them, so their time zone goes along with a date.
 */
export function filled(values: FilterValues): FilterValues {
    const set = Object.fromEntries(Object.entries(values).filter(([name, value]) => value && name !== 'zone'));

    return set.from || set.to || set.period ? { ...set, zone: Intl.DateTimeFormat().resolvedOptions().timeZone } : set;
}

/** How many entries the filters being chosen would leave, asked of the server at `url`. */
export function LiveCount({
    url,
    values,
    total,
    few,
}: {
    url: string;
    values: FilterValues;
    total?: number;
    /** Said instead of a number the server keeps back for a small group. */
    few?: string;
}) {
    const t = useT();
    const query = new URLSearchParams(filled(values)).toString();
    const address = query ? `${url}${url.includes('?') ? '&' : '?'}${query}` : url;
    const [answer, setAnswer] = useState<{ asked: string; count: number; few?: boolean } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);
    const lookup = useLookup();

    useEffect(() => {
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        lookup.get<{ count: number; few?: boolean }>(address).then(
            (found) => setAnswer({ asked: address, ...found }),
            () => setAnswer('failed'),
        );

        return lookup.cancel;
    }, [address, attempt, lookup]);

    const failed = answer === 'failed';
    const current = answer !== null && answer !== 'failed' && answer.asked === address ? answer : null;
    const count = current?.count ?? null;

    return (
        <div className="reach-line">
            <Pending
                busy={!failed && count === null}
                label={t('safety.counting')}
                error={failed ? t('safety.count_failed') : undefined}
                onRetry={() => setAttempt((tries) => tries + 1)}
            >
                {count !== null && (
                    <p role="status" className="muted">
                        {current?.few
                            ? few
                            : total === undefined
                              ? t('filter.matches_only', { count })
                              : t('filter.matches', { count, total })}
                    </p>
                )}
            </Pending>
        </div>
    );
}
