import { Link, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Icon } from '../components/icons';
import { Avatar, buttonClass, EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT, type Key } from '../lib/i18n';

const tabs = ['posts', 'about', 'friends', 'photos'] as const;

export default function Profile() {
    const t = useT();
    const { user, locale } = usePage().props;
    const [tab, setTab] = useState<(typeof tabs)[number]>('posts');
    const me = user!;
    const date = (value: string) =>
        new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(value),
        );

    const details: [Key, string | null][] = [
        ['field.email', me.email],
        ['field.birth_date', me.birthDate && date(me.birthDate)],
        ['field.gender', me.gender && t(`gender.${me.gender}`)],
        ['profile.joined', date(me.joinedAt)],
    ];

    return (
        <AppLayout title={me.name} sidebars={false}>
            <section className="card overflow-hidden">
                <div className="cover" />
                <div className="profile-head">
                    <Avatar user={me} className="avatar-profile" />
                    <h1 className="min-w-0 flex-1 text-center text-2xl font-bold break-words sm:pb-3 sm:text-left">
                        {me.name}
                    </h1>
                    <Link href="/settings/profile" className={`${buttonClass('secondary')} sm:mb-3`}>
                        <Icon name="gear" />
                        {t('profile.edit')}
                    </Link>
                </div>
                <div role="tablist" aria-label={t('profile.sections')} className="profile-tabs">
                    {tabs.map((name) => (
                        <button
                            key={name}
                            type="button"
                            role="tab"
                            id={`tab-${name}`}
                            aria-selected={tab === name}
                            aria-controls="profile-panel"
                            onClick={() => setTab(name)}
                            className="profile-tab"
                        >
                            {t(`profile.${name}`)}
                        </button>
                    ))}
                </div>
            </section>

            <div role="tabpanel" id="profile-panel" aria-labelledby={`tab-${tab}`}>
                {tab === 'about' ? (
                    <section className="card-body">
                        <dl className="form-stack">
                            {details.map(([label, value]) => (
                                <div key={label} className="detail">
                                    <dt className="muted">{t(label)}</dt>
                                    <dd className="break-words">{value ?? t('profile.not_specified')}</dd>
                                </div>
                            ))}
                        </dl>
                    </section>
                ) : (
                    <EmptyState title={t('section.unavailable_title')} text={t(`profile.${tab}_empty`)} />
                )}
            </div>
        </AppLayout>
    );
}
