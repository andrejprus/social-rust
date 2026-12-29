import { usePage } from '@inertiajs/react';

import { useT, type Key } from '../lib/i18n';
import type { PublicCard } from '../types';
import { AppIcon, type IconName } from './AppIcon';

/** The fields of a card that the server chose to show. */
export function ProfileDetails({ card }: { card: PublicCard }) {
    const t = useT();
    const { locale } = usePage().props;
    const date = (value: string) =>
        new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(value),
        );
    const details: [Key, IconName, string | null][] = [
        ['field.latin_name', 'user', card.latinName],
        ['field.pronunciation', 'about', card.pronunciation],
        ['field.bio', 'about', card.bio],
        ['field.birth_date', 'birthday', card.birthDate && date(card.birthDate)],
        ['field.gender', 'gender', card.gender && t(`gender.${card.gender}`)],
    ];
    const shown = details.filter(([, , value]) => value);

    return shown.length === 0 ? (
        <p className="muted">{t('profile.nothing_shared')}</p>
    ) : (
        <dl className="form-stack">
            {shown.map(([label, icon, value]) => (
                <div key={label} className="detail">
                    <dt className="muted flex items-center gap-2">
                        <AppIcon name={icon} />
                        {t(label)}
                    </dt>
                    <dd className="break-words">{value}</dd>
                </div>
            ))}
        </dl>
    );
}
