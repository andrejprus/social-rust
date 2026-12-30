import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import type { Audience, ProfilePart, Reach } from '../types';
import { Pending } from './Loading';
import { useLookup } from '../lib/lookup';

/** Who sees something, in words. */
export function ReachText({ reach }: { reach: Reach | undefined }) {
    const t = useT();

    if (!reach) return null;

    const members = reach.members === 1 ? t('privacy.reach_one') : t('privacy.reach_many', { count: reach.members });
    const sentences = [
        reach.members === 0 && !reach.signedOut ? t('privacy.reach_none') : members,
        reach.signedOut ? t('privacy.reach_signed_out') : '',
    ];

    return <p className="muted">{sentences.join(' ').trim()}</p>;
}

/** How many people the audiences now chosen in the form would reach, saved or not. */
export function useReach(choices: Partial<Record<ProfilePart, Audience>>) {
    const query = new URLSearchParams(choices as Record<string, string>).toString();
    const [answer, setAnswer] = useState<{ asked: string; reach: Record<ProfilePart, Reach> } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);
    const lookup = useLookup();

    useEffect(() => {
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        lookup.get<Record<ProfilePart, Reach>>(`/settings/privacy/reach?${query}`).then(
            (reach) => setAnswer({ asked: query, reach }),
            () => setAnswer('failed'),
        );

        return lookup.cancel;
    }, [query, attempt, lookup]);

    const failed = answer === 'failed';
    const reach = answer !== null && answer !== 'failed' && answer.asked === query ? answer.reach : null;

    return { failed, reach, busy: !failed && reach === null, retry: () => setAttempt((count) => count + 1) };
}

/** The count under an audience, with its progress and a retry. */
export function ReachLine({ asked, part }: { asked: ReturnType<typeof useReach>; part: ProfilePart }) {
    const t = useT();

    return (
        <div className="reach-line">
            <Pending
                busy={asked.busy}
                label={t('privacy.reach_checking')}
                error={asked.failed ? t('privacy.reach_failed') : undefined}
                onRetry={asked.retry}
            >
                <ReachText reach={asked.reach?.[part]} />
            </Pending>
        </div>
    );
}
