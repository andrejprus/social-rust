import { Link } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { GrowingList } from '../../components/GrowingList';
import { PersonRow } from '../../components/PersonRow';
import { buttonClass, EmptyState } from '../../components/ui';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

export default function FriendsOfProfile({
    owner,
    friends,
    count,
    mutual,
}: {
    owner: { name: string; handle: string };
    /** Nothing when the list is not shared with the reader, absent where reading it failed. */
    friends?: { data: PersonSummary[] } | null;
    count: number;
    mutual: number;
}) {
    const t = useT();
    const id = useId();
    const title = t('friends.of', { name: owner.name });

    return (
        <>
            <h1 className="title-page break-words">{title}</h1>
            <Link href={`/u/${owner.handle}`} className={buttonClass('secondary')}>
                <AppIcon name="back" />
                {t('friends.back_to_profile')}
            </Link>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {friends === null ? t('nav.friends') : t('friends.list_title', { count })}
                </h2>
                {friends !== null && mutual > 0 && <p className="muted">{t('friends.mutual', { count: mutual })}</p>}
                {friends === null ? (
                    <EmptyState icon="lock" title={t('friends.private_list')} text={t('friends.private_list_text')} />
                ) : (
                    <GrowingList
                        name="friends"
                        items={friends?.data}
                        empty={
                            <EmptyState
                                icon="friends"
                                title={t('friends.none_shown')}
                                text={t('friends.none_shown_text')}
                            />
                        }
                    >
                        {(rows) => (
                            <ul className="rows">
                                {rows.map((person) => (
                                    <PersonRow key={person.id} person={person} />
                                ))}
                            </ul>
                        )}
                    </GrowingList>
                )}
            </section>
        </>
    );
}

FriendsOfProfile.layout = inApp<{ owner: { name: string } }>(({ owner }, t) => ({
    title: t('friends.of', { name: owner.name }),
    sidebars: false,
}));
