import type { SharedPageProps } from '@inertiajs/core';
import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../components/AppIcon';
import { CopyLink } from '../components/CopyLink';
import { FollowActions } from '../components/FollowActions';
import { FriendActions } from '../components/FriendActions';
import { ConfirmDialog } from '../components/Dialog';
import { ProfileDetails } from '../components/ProfileDetails';
import { ProfileWall, type Wall } from '../components/posts/ProfileWall';
import { PresenceMark } from '../components/PresenceMark';
import { Avatar, Button, buttonClass } from '../components/ui';
import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import { inApp, inGuest } from '../layouts/frames';
import type { ProfilePart, PublicCard, Relationship } from '../types';

export default function Profile({
    card,
    own,
    closed = [],
    blocked,
    relationship,
    friendList = false,
    followList = false,
    shareable = false,
    wall,
}: {
    /** The posts the visitor may read. */
    wall?: Wall;
    /** Absent for somebody the visitor blocked. */
    card: PublicCard | null;
    own: boolean;
    closed?: ProfilePart[];
    blocked?: { id: number; name: string };
    /** Absent for guests and on one's own profile. */
    relationship?: Relationship | null;
    /** The reader may open the friend list. */
    friendList?: boolean;
    /** The reader may open the followers and followed. */
    followList?: boolean;
    /** One's own profile, or its owner lets others pass it on. */
    shareable?: boolean;
}) {
    if (blocked || !card) return blocked ? <Blocked id={blocked.id} name={blocked.name} /> : null;

    return (
        <Shown
            card={card}
            own={own}
            closed={closed}
            relationship={relationship}
            friendList={friendList}
            followList={followList}
            shareable={shareable}
            wall={wall}
        />
    );
}

/** The outline of a profile with nothing of the person but the name the visitor knew. */
function Blocked({ id, name }: { id: number; name: string }) {
    const t = useT();
    const [asking, setAsking] = useState(false);
    const action = useAction();
    const unblock = () =>
        router.delete(
            `/settings/blocks/${id}`,
            action.track('unblock', {
                data: { confirmed: true, from_profile: true },
                onSuccess: () => setAsking(false),
            }),
        );

    return (
        <>
            <section className="card overflow-hidden">
                <div className="cover" />
                <div className="profile-head pb-4">
                    <Avatar user={{ name, avatarUrl: null }} className="avatar-profile" />
                    <div className="min-w-0 flex-1 text-center sm:basis-56 sm:text-left">
                        <h1 className="text-2xl font-bold break-words">{name}</h1>
                        <p className="muted label-icon">
                            <AppIcon name="forbidden" />
                            {t('block.you_blocked')}
                        </p>
                    </div>
                    <div className="profile-actions">
                        <Link href="/settings/blocks" className={buttonClass('secondary')}>
                            <AppIcon name="list-check" />
                            {t('block.list')}
                        </Link>
                        <Button type="button" variant="secondary" icon="check" onClick={() => setAsking(true)}>
                            {t('block.unblock')}
                        </Button>
                    </div>
                </div>
            </section>
            <ConfirmDialog
                open={asking}
                title={t('block.unblock_title', { name })}
                text={t('block.unblock_text')}
                confirmLabel={t('block.unblock')}
                icon="check"
                variant="primary"
                busy={action.running !== null}
                onClose={() => setAsking(false)}
                onConfirm={unblock}
            />
        </>
    );
}

function Shown({
    card,
    own,
    closed,
    relationship,
    friendList,
    followList,
    shareable,
    wall,
}: {
    wall?: Wall;
    card: PublicCard;
    own: boolean;
    closed: ProfilePart[];
    relationship?: Relationship | null;
    friendList: boolean;
    followList: boolean;
    shareable: boolean;
}) {
    const t = useT();
    const { user } = usePage().props;
    const person = { name: card.name, avatarUrl: card.avatarUrl };
    const details = (
        <section className="card-body">
            <h2 className="title-card">{t('profile.about')}</h2>
            <ProfileDetails card={card} closed={closed} />
        </section>
    );

    // Visitors without an account get the card alone.
    if (!user?.handle) {
        return (
            <>
                <article className="card-body form-stack">
                    <div className="flex flex-col items-center gap-2 text-center">
                        <Avatar user={person} className="avatar-large" />
                        <h1 className="title-page break-words">{card.name}</h1>
                        <p className="muted">@{card.handle}</p>
                    </div>
                    <ProfileDetails card={card} />
                </article>
                {wall && <ProfileWall wall={wall} />}
            </>
        );
    }

    return (
        <>
            <section className="card overflow-hidden">
                <div className="cover" />
                <div className="profile-head pb-4">
                    <Avatar user={person} className="avatar-profile" />
                    <div className="min-w-0 flex-1 text-center sm:basis-56 sm:text-left">
                        <h1 className="text-2xl font-bold break-words">{card.name}</h1>
                        <p className="muted">@{card.handle}</p>
                        {!own && <PresenceMark id={card.id} />}
                    </div>
                    <div className="profile-actions">
                        {shareable && <CopyLink path={`/u/${card.handle}`} />}
                        {friendList && (
                            <Link
                                href={own ? '/friends' : `/u/${card.handle}/friends`}
                                className={buttonClass('secondary')}
                            >
                                <AppIcon name="friends" />
                                {t('nav.friends')}
                            </Link>
                        )}
                        {followList && (
                            <Link
                                href={own ? '/following?kind=followers' : `/u/${card.handle}/followers`}
                                className={buttonClass('secondary')}
                            >
                                <AppIcon name="rss" />
                                {t('follow.kind_followers')}
                            </Link>
                        )}
                        {relationship && (
                            <FollowActions
                                id={card.id}
                                name={card.name}
                                state={relationship.follow}
                                atOnce={relationship.followAtOnce}
                            />
                        )}
                        {own ? (
                            <Link href="/settings/profile" className={buttonClass('secondary')}>
                                <AppIcon name="edit" />
                                {t('profile.edit')}
                            </Link>
                        ) : (
                            <Link href={`/settings/blocks/new/${card.id}`} className={buttonClass('secondary')}>
                                <AppIcon name="forbidden" />
                                {t('block.action')}
                            </Link>
                        )}
                    </div>
                </div>
            </section>
            {relationship && <FriendActions id={card.id} name={card.name} relationship={relationship} />}
            {details}
            {wall && <ProfileWall wall={wall} />}
        </>
    );
}

interface Framed {
    card: PublicCard | null;
    blocked?: { name: string };
}

const full = inApp<Framed>(({ card, blocked }) => ({ title: blocked?.name ?? card?.name ?? '', sidebars: false }));
// Visitors without an account get the card alone.
const bare = inGuest<Framed>(({ card }) => ({ title: card?.name ?? '', variant: 'document' }));

Profile.layout = (props: SharedPageProps) => {
    const { card, blocked } = props as unknown as Framed;
    if (blocked) return full(props);
    if (!card) return [];

    return props.user?.handle ? full(props) : bare(props);
};
