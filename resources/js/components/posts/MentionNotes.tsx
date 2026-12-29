import { useEffect, useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Pending } from '../Loading';
import { mentionsOf } from './mentions';
import type { PostBlock } from './types';

/**
 * Under the editor: whom the text mentions and who of them will get no link. Profiles open in
 * a new tab, so that the text being written stays where it is.
 */
export function MentionNotes({ blocks }: { blocks: PostBlock[] }) {
    const t = useT();
    const mentions = mentionsOf(blocks).filter(({ mark }) => mark.user !== undefined);
    const ids = mentions.map(({ mark }) => mark.user).join(',');
    const [answer, setAnswer] = useState<{ asked: string; unavailable: number[] } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);

    useEffect(() => {
        if (!ids) return;
        const abort = new AbortController();
        setAnswer((previous) => (previous === 'failed' ? null : previous));
        fetch(`/posts/mentions/check?ids=${ids}`, {
            headers: { Accept: 'application/json' },
            credentials: 'same-origin',
            signal: abort.signal,
        })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then(({ unavailable }: { unavailable: number[] }) => setAnswer({ asked: ids, unavailable }))
            .catch(() => {
                if (!abort.signal.aborted) setAnswer('failed');
            });

        return () => abort.abort();
    }, [ids, attempt]);

    if (mentions.length === 0) return null;
    const failed = answer === 'failed';
    const known = answer !== null && answer !== 'failed' ? answer : null;

    return (
        <section className="mention-notes" aria-label={t('posts.mentions_in_post')}>
            <p className="label-icon">
                <AppIcon name="at" />
                {t('posts.mentions_in_post')}
            </p>
            <ul>
                {mentions.map(({ name, mark }) => (
                    <li key={mark.user}>
                        <a href={`/profiles/${mark.user}`} className="link" target="_blank" rel="noopener">
                            {name}
                            <span className="sr-only"> {t('posts.mention_new_tab')}</span>
                        </a>
                        {known?.unavailable.includes(mark.user!) && (
                            <span className="status status-quiet">
                                <AppIcon name="forbidden" />
                                {t('posts.mention_unreachable')}
                            </span>
                        )}
                    </li>
                ))}
            </ul>
            <Pending
                busy={!failed && known?.asked !== ids}
                label={t('posts.mention_checking')}
                error={failed ? t('posts.mention_check_failed') : undefined}
                onRetry={() => setAttempt((tries) => tries + 1)}
            />
        </section>
    );
}
