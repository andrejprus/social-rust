import { router, usePage, WhenVisible } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Button } from '../ui';

export interface Decision {
    id: number;
    kind: 'split' | 'prefer' | 'allow_copies' | 'hide_shell';
    author: string;
    excerpt: string;
}

function List({ choices }: { choices: Decision[] }) {
    const t = useT();
    const [busy, setBusy] = useState<number | null>(null);
    const remove = (id: number) => {
        setBusy(id);
        router.delete(`/feed/choices/${id}`, {
            preserveScroll: true,
            preserveState: true,
            onSuccess: () => router.reload({ only: ['choices'] }),
            onFinish: () => setBusy(null),
        });
    };
    if (choices.length === 0) return <p className="muted">{t('feed.choices_none')}</p>;

    return (
        <ul className="rows">
            {choices.map((choice) => (
                <li key={choice.id} className="row flex-wrap">
                    <div className="min-w-0 flex-1">
                        <p className="font-semibold">{t(`feed.choice_${choice.kind}` as Key)}</p>
                        <p className="muted break-words">
                            {choice.author ? `${choice.author}: ${choice.excerpt}` : t('feed.choice_gone')}
                        </p>
                    </div>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="undo"
                        busy={busy === choice.id}
                        onClick={() => remove(choice.id)}
                    >
                        {t('feed.choice_remove')}
                    </Button>
                </li>
            ))}
        </ul>
    );
}

/** The reader's standing decisions about stacks, read when they come into view. */
export function FeedChoices({ choices }: { choices?: Decision[] }) {
    const t = useT();
    const retry = useAction<'retry'>();
    const failed = usePage().rescuedProps?.includes('choices') ?? false;

    return (
        <section className="card-body form-stack" aria-labelledby="feed-choices">
            <h2 id="feed-choices" className="title-card label-icon">
                <AppIcon name="duplicate" />
                {t('feed.choices_title')}
            </h2>
            {failed ? (
                <ErrorState
                    text={t('feed.choices_failed')}
                    busy={retry.running === 'retry'}
                    onRetry={() => router.reload(retry.track('retry', { only: ['choices'] }))}
                />
            ) : (
                <WhenVisible data="choices" fallback={<Skeleton shape="post" />}>
                    {choices ? <List choices={choices} /> : <Skeleton shape="post" />}
                </WhenVisible>
            )}
        </section>
    );
}
