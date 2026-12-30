import { Deferred, Link, router, usePage, useRemember } from '@inertiajs/react';
import { useId } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Avatar, Button, buttonClass, ErrorText } from '../ui';
import { Card } from './FeedCard';
import { toast } from '../../lib/toast';
import type { Suggestion } from './types';
import type { PostView } from '../posts/types';

/** Somewhere to start for a reader whose feed has nothing to draw from. */
export function FeedWelcome({
    first,
    suggestions,
    sample,
}: {
    first: boolean;
    suggestions?: Suggestion[];
    sample?: PostView[];
}) {
    const t = useT();
    const action = useAction<'retry'>();
    // Open on the first visit; afterwards it waits to be asked. Coming back keeps it as left.
    const [open, setOpen] = useRemember(first, 'feed-welcome');
    const id = useId();

    return (
        <section className="card-body feed-welcome">
            <h2 className="title-card">
                <button type="button" aria-expanded={open} aria-controls={id} onClick={() => setOpen(!open)}>
                    <AppIcon name="user-plus" />
                    <span>{t('feed.welcome_title')}</span>
                    <AppIcon name={open ? 'collapse' : 'expand'} />
                </button>
            </h2>
            <div id={id} className="form-stack mt-4" hidden={!open}>
                <p className="muted">{t('feed.welcome_text')}</p>
                <Deferred
                    data={['suggestions', 'sample']}
                    fallback={<Skeleton shape="list" />}
                    rescue={
                        <ErrorState
                            text={t('feed.welcome_failed')}
                            busy={action.running === 'retry'}
                            onRetry={() => router.reload(action.track('retry', { only: ['suggestions', 'sample'] }))}
                        />
                    }
                >
                    <Suggested suggestions={suggestions ?? []} />
                    {(sample?.length ?? 0) > 0 && (
                        <section className="form-stack" aria-labelledby="sample">
                            <h3 id="sample" className="label label-icon">
                                <AppIcon name="posts" />
                                {t('feed.example')}
                            </h3>
                            <p className="muted">{t('feed.example_text')}</p>
                            {sample!.map((post) => (
                                <Card key={post.id} post={post} />
                            ))}
                        </section>
                    )}
                </Deferred>
                <div className="flex flex-wrap gap-2">
                    <Link href="/feed/sources#add-source" className={buttonClass('secondary')}>
                        <AppIcon name="search" />
                        {t('feed.find_author')}
                    </Link>
                    <Link href="/feed/sources" className={buttonClass('secondary')}>
                        <AppIcon name="rss" />
                        {t('feed.sources')}
                    </Link>
                    <Link href="/people" className={buttonClass('secondary')}>
                        <AppIcon name="user-search" />
                        {t('nav.people')}
                    </Link>
                    <Link href="/starter-sets" className={buttonClass('secondary')}>
                        <AppIcon name="star" />
                        {t('nav.starter_sets')}
                    </Link>
                </div>
            </div>
        </section>
    );
}

export function Suggested({ suggestions }: { suggestions: Suggestion[] }) {
    const t = useT();
    const action = useAction<number>();
    const { errors } = usePage().props;

    if (suggestions.length === 0) return <p className="muted">{t('feed.no_suggestions')}</p>;

    return (
        <section className="form-stack" aria-labelledby="suggested">
            <h3 id="suggested" className="label">
                {t('feed.suggested')}
            </h3>
            <ul className="rows">
                {suggestions.map(({ person, topics }) => (
                    <li key={person.id} className="row flex-wrap">
                        <Avatar user={person} />
                        <div className="min-w-0 flex-1">
                            <Link href={`/u/${person.handle}`} className="link break-words">
                                {person.name}
                            </Link>
                            {topics.length > 0 && (
                                <p className="muted break-words">
                                    {topics.map((topic) => t(`interest.${topic}` as Key)).join(', ')}
                                </p>
                            )}
                        </div>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="rss"
                            busy={action.running === person.id}
                            aria-label={t('follow.follow_label', { name: person.name })}
                            onClick={() =>
                                // Whoever is followed is no longer suggested; a refusal brings them back.
                                router
                                    .optimistic<{ suggestions?: Suggestion[] }>((props) => ({
                                        suggestions: props.suggestions?.filter((one) => one.person.id !== person.id),
                                    }))
                                    .post(
                                        '/following',
                                        { author: person.id, via: 'suggestion' },
                                        action.track(person.id, {
                                            preserveScroll: true,
                                            onError: () => toast('follow.failed', 'error'),
                                        }),
                                    )
                            }
                        >
                            {t('follow.follow')}
                        </Button>
                    </li>
                ))}
            </ul>
            <ErrorText>{errors.follow}</ErrorText>
        </section>
    );
}
