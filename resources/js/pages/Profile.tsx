import { Link, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Icon } from '../components/icons';
import { Avatar, buttonClass, Card, EmptyState, mutedClass } from '../components/ui';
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
            <Card className="overflow-hidden">
                <div className="h-36 bg-linear-to-r from-orange-700 via-orange-500 to-amber-300 sm:h-56" />
                <div className="flex flex-col items-center gap-3 px-4 sm:flex-row sm:items-end">
                    <Avatar user={me} className="-mt-16 h-32 w-32 text-4xl ring-4 ring-white dark:ring-zinc-900" />
                    <h1 className="min-w-0 flex-1 text-center text-2xl font-bold break-words sm:pb-3 sm:text-left">
                        {me.name}
                    </h1>
                    <Link href="/settings/profile" className={`${buttonClass('secondary')} gap-2 sm:mb-3`}>
                        <Icon name="settings" />
                        {t('profile.edit')}
                    </Link>
                </div>
                <div
                    role="tablist"
                    aria-label={t('profile.sections')}
                    className="mt-3 flex overflow-x-auto border-t border-black/10 px-2 dark:border-white/10"
                >
                    {tabs.map((name) => (
                        <button
                            key={name}
                            type="button"
                            role="tab"
                            id={`tab-${name}`}
                            aria-selected={tab === name}
                            aria-controls="profile-panel"
                            onClick={() => setTab(name)}
                            className="min-h-12 border-b-3 border-transparent px-4 text-sm font-semibold text-zinc-600 aria-selected:border-orange-700 aria-selected:text-orange-700 dark:text-zinc-400 dark:aria-selected:text-orange-400"
                        >
                            {t(`profile.${name}`)}
                        </button>
                    ))}
                </div>
            </Card>

            <div role="tabpanel" id="profile-panel" aria-labelledby={`tab-${tab}`}>
                {tab === 'about' ? (
                    <Card>
                        <dl className="space-y-3">
                            {details.map(([label, value]) => (
                                <div key={label} className="grid gap-1 sm:grid-cols-[10rem_minmax(0,1fr)]">
                                    <dt className={mutedClass}>{t(label)}</dt>
                                    <dd className="break-words">{value ?? t('profile.not_specified')}</dd>
                                </div>
                            ))}
                        </dl>
                    </Card>
                ) : (
                    <EmptyState title={t('section.unavailable_title')} text={t(`profile.${tab}_empty`)} />
                )}
            </div>
        </AppLayout>
    );
}
