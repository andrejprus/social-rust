import { Link, usePage } from '@inertiajs/react';

import { AppIcon } from '../components/AppIcon';
import { CopyLink } from '../components/CopyLink';
import { ProfileDetails } from '../components/ProfileDetails';
import { Avatar, buttonClass } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import GuestLayout from '../layouts/GuestLayout';
import { useT } from '../lib/i18n';
import type { ProfilePart, PublicCard } from '../types';

export default function Profile({
    card,
    own,
    closed = [],
}: {
    card: PublicCard;
    own: boolean;
    closed?: ProfilePart[];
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
            <GuestLayout title={card.name} variant="document">
                <article className="card-body form-stack">
                    <div className="flex flex-col items-center gap-2 text-center">
                        <Avatar user={person} className="avatar-large" />
                        <h1 className="title-page break-words">{card.name}</h1>
                        <p className="muted">@{card.handle}</p>
                    </div>
                    <ProfileDetails card={card} />
                </article>
            </GuestLayout>
        );
    }

    return (
        <AppLayout title={card.name} sidebars={false}>
            <section className="card overflow-hidden">
                <div className="cover" />
                <div className="profile-head pb-4">
                    <Avatar user={person} className="avatar-profile" />
                    <div className="min-w-0 flex-1 text-center sm:text-left">
                        <h1 className="text-2xl font-bold break-words">{card.name}</h1>
                        <p className="muted">@{card.handle}</p>
                    </div>
                    <CopyLink path={`/u/${card.handle}`} />
                    {own && (
                        <Link href="/settings/profile" className={buttonClass('secondary')}>
                            <AppIcon name="edit" />
                            {t('profile.edit')}
                        </Link>
                    )}
                </div>
            </section>
            {details}
        </AppLayout>
    );
}
