import { Link } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { GrowingList } from '../../components/GrowingList';
import { PersonRow } from '../../components/PersonRow';
import { buttonClass, EmptyState } from '../../components/ui';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

export default function FollowsOfProfile({
    owner,
    tab,
    people,
    count,
}: {
    owner: { name: string; handle: string };
    tab: 'followers' | 'following';
    /** Nothing when the lists are not shared with the reader, absent where reading them failed. */
    people?: { data: { id: number; person: PersonSummary; mutual: boolean }[] } | null;
    count: number;
}) {
    const t = useT();
    const id = useId();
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
                    {people !== null && ` (${count})`}
                </h2>
                {people === null ? (
                    <EmptyState icon="lock" title={t('follow.private_list')} text={t('follow.private_list_text')} />
                ) : (
                    <GrowingList
                        name="people"
                        items={people?.data}
                        empty={
                            <EmptyState icon="rss" title={t('follow.none_shown')} text={t('follow.none_shown_text')} />
                        }
                    >
                        {(rows) => (
                            <ul className="rows">
                                {rows.map(({ id: key, person, mutual }) => (
                                    <PersonRow key={key} person={person}>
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
                    </GrowingList>
                )}
            </section>
        </>
    );
}

FollowsOfProfile.layout = inApp<{ tab: 'followers' | 'following'; owner: { name: string } }>(({ tab, owner }, t) => ({
    title: t(`follow.of_${tab}`, { name: owner.name }),
    sidebars: false,
}));
