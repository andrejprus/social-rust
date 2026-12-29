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

export default function FriendsOfProfile({
    owner,
    friends,
    mutual,
}: {
    owner: { name: string; handle: string };
    /** Absent when the list is not shared with the reader. */
    friends: { items: PersonSummary[]; total: number; previous: string | null; next: string | null } | null;
    mutual: number;
}) {
    const t = useT();
    const id = useId();
    const action = useAction();
    const refreshing = useLatched(action.running === 'list');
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
                    {friends ? t('friends.list_title', { count: friends.total }) : t('nav.friends')}
                </h2>
                {friends && mutual > 0 && <p className="muted">{t('friends.mutual', { count: mutual })}</p>}
                {!friends ? (
                    <EmptyState icon="lock" title={t('friends.private_list')} text={t('friends.private_list_text')} />
                ) : refreshing ? (
                    <Skeleton shape="list" />
                ) : friends.items.length === 0 ? (
                    <EmptyState icon="friends" title={t('friends.none_shown')} text={t('friends.none_shown_text')} />
                ) : (
                    <ul className="rows">
                        {friends.items.map((person) => (
                            <PersonRow key={person.id} person={person} />
                        ))}
                    </ul>
                )}
                {friends && (
                    <Pager label={title} previous={friends.previous} next={friends.next} visit={action.track('list')} />
                )}
            </section>
        </>
    );
}

FriendsOfProfile.layout = inApp<{ owner: { name: string } }>(({ owner }, t) => ({
    title: t('friends.of', { name: owner.name }),
    sidebars: false,
}));
