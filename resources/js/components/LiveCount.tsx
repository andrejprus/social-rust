import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import type { FilterValues } from './FilterPanel';
import { Pending } from './Loading';

/**
 * The filters that are set, as they go into an address. Days are cut where the reader sees
 * them, so their time zone goes along with a date.
 */
export function filled(values: FilterValues): FilterValues {
    const set = Object.fromEntries(Object.entries(values).filter(([name, value]) => value && name !== 'zone'));

    return set.from || set.to || set.period ? { ...set, zone: Intl.DateTimeFormat().resolvedOptions().timeZone } : set;
}

/** How many entries the filters being chosen would leave, asked of the server at `url`. */
export function LiveCount({ url, values, total }: { url: string; values: FilterValues; total?: number }) {
    const t = useT();
    const query = new URLSearchParams(filled(values)).toString();
    const address = query ? `${url}${url.includes('?') ? '&' : '?'}${query}` : url;
    const [answer, setAnswer] = useState<{ asked: string; count: number } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        const abort = new AbortController();
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        fetch(address, { headers: { Accept: 'application/json' }, signal: abort.signal })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then(({ count }: { count: number }) => setAnswer({ asked: address, count }))
            .catch(() => {
                if (!abort.signal.aborted) setAnswer('failed');
            });

        return () => abort.abort();
    }, [address, attempt]);

    const failed = answer === 'failed';
    const count = answer !== null && answer !== 'failed' && answer.asked === address ? answer.count : null;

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
                        {total === undefined
                            ? t('filter.matches_only', { count })
                            : t('filter.matches', { count, total })}
                    </p>
                )}
            </Pending>
        </div>
    );
}
