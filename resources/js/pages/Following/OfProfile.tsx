import { Link } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { PersonRow } from '../../components/PersonRow';
import { buttonClass, EmptyState } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

export default function FollowsOfProfile({
    owner,
    tab,
    people,
}: {
    owner: { name: string; handle: string };
    tab: 'followers' | 'following';
    /** Absent when the lists are not shared with the reader. */
    people: {
        items: { person: PersonSummary; mutual: boolean }[];
        total: number;
        previous: string | null;
        next: string | null;
    } | null;
}) {
    const t = useT();
    const id = useId();
    const action = useAction();
    const refreshing = useLatched(action.running === 'list');
    const title = t(`follow.of_${tab}`, { name: owner.name });

    return (
        <>
            <h1 className="title-page break-words">{title}</h1>
            <div className="flex flex-wrap gap-2">
                <Link href={`/u/${owner.handle}`} className={buttonClass('secondary')}>
                    <AppIcon name="back" />
                    {t('friends.back_to_profile')}
                </Link>
                {(['followers', 'following'] as const).map((side) => (
                    <Link
                        key={side}
                        href={`/u/${owner.handle}/followers?tab=${side}`}
                        aria-current={side === tab ? 'page' : undefined}
                        className={buttonClass(side === tab ? 'primary' : 'secondary')}
                    >
                        <AppIcon name={side === 'followers' ? 'friends' : 'rss'} />
                        {t(`follow.kind_${side}`)}
                    </Link>
                ))}
            </div>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="rss" />
                    {t(`follow.kind_${tab}`)}
                    {people && ` (${people.total})`}
                </h2>
                {!people ? (
                    <EmptyState icon="lock" title={t('follow.private_list')} text={t('follow.private_list_text')} />
                ) : refreshing ? (
                    <Skeleton shape="list" />
                ) : people.items.length === 0 ? (
                    <EmptyState icon="rss" title={t('follow.none_shown')} text={t('follow.none_shown_text')} />
                ) : (
                    <ul className="rows">
                        {people.items.map(({ person, mutual }) => (
                            <PersonRow key={person.id} person={person}>
                                {mutual && (
                                    <p className="muted label-icon">
                                        <AppIcon name="compare" />
                                        {t('follow.mutual')}
                                    </p>
                                )}
                            </PersonRow>
                        ))}
                    </ul>
                )}
                {people && (
                    <Pager label={title} previous={people.previous} next={people.next} visit={action.track('list')} />
                )}
            </section>
        </>
    );
}

FollowsOfProfile.layout = inApp<{ tab: 'followers' | 'following'; owner: { name: string } }>(({ tab, owner }, t) => ({
    title: t(`follow.of_${tab}`, { name: owner.name }),
    sidebars: false,
}));
