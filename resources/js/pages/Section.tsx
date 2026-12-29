import { Link, usePage } from '@inertiajs/react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { PinButton } from '../components/PinButton';
import { StatusBadge } from '../components/StatusBadge';
import { buttonClass, EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT, type Key } from '../lib/i18n';
import { iconOfPath } from '../lib/routes';

interface Action {
    href: string;
    label: Key;
    icon: IconName;
}

const feed: Action = { href: '/feed', label: 'action.feed', icon: 'home' };
const privacy: Action = { href: '/settings/privacy', label: 'action.privacy', icon: 'lock' };
const photo: Action = { href: '/settings/profile', label: 'home.add_photo', icon: 'photo' };
const profile: Action = { href: '/settings/profile', label: 'action.profile', icon: 'user' };
const security: Action = { href: '/settings/security', label: 'action.security', icon: 'key' };

/** Something that does work today, for each screen that has nothing yet. */
const actions: Record<string, Action> = {
    people: privacy,
    messages: privacy,
    dating: privacy,
    photos: photo,
    create_photo: photo,
    groups: profile,
    jobs: profile,
    pages: profile,
    notifications: security,
};

/** A part of the portal that is not built yet: what cannot be done there, and what can. */
export default function SectionPage({ section }: { section: string }) {
    const t = useT();
    const { url, props } = usePage();
    const pinnable = props.navigation.modules.some((module) => module.key === section);
    const title = t(`nav.${section}` as Key);
    const action = actions[section] ?? feed;

    return (
        <AppLayout title={title}>
            <div className="flex items-center justify-between gap-2">
                <h1 className="title-page">{title}</h1>
                {pinnable && <PinButton module={section} />}
            </div>
            <EmptyState
                icon={iconOfPath(url)}
                title={t('section.unavailable_title')}
                text={t(`section.${section}` as Key)}
            >
                <div className="mt-4 flex flex-col items-center gap-3">
                    <StatusBadge status="planned" />
                    <Link href={action.href} className={buttonClass('secondary')}>
                        <AppIcon name={action.icon} />
                        {t(action.label)}
                    </Link>
                </div>
            </EmptyState>
        </AppLayout>
    );
}
