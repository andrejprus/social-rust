import { usePage } from '@inertiajs/react';

import { useT, type Key } from '../lib/i18n';
import type { PublicCard } from '../types';

/** The fields of a card that the server chose to show. */
export function ProfileDetails({ card }: { card: PublicCard }) {
    const t = useT();
    const { locale } = usePage().props;
    const date = (value: string) =>
        new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(value),
        );
    const details: [Key, string | null][] = [
        ['field.latin_name', card.latinName],
        ['field.pronunciation', card.pronunciation],
        ['field.bio', card.bio],
        ['field.birth_date', card.birthDate && date(card.birthDate)],
        ['field.gender', card.gender && t(`gender.${card.gender}`)],
    ];
    const shown = details.filter(([, value]) => value);

    return shown.length === 0 ? (
        <p className="muted">{t('profile.nothing_shared')}</p>
    ) : (
        <dl className="form-stack">
            {shown.map(([label, value]) => (
                <div key={label} className="detail">
                    <dt className="muted">{t(label)}</dt>
                    <dd className="break-words">{value}</dd>
                </div>
            ))}
        </dl>
    );
}
