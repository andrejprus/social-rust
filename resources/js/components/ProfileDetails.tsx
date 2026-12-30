import { usePage } from '@inertiajs/react';

import { useT, type Key } from '../lib/i18n';
import type { ProfilePart, PublicCard } from '../types';
import { AppIcon, type IconName } from './AppIcon';
import { profileParts } from './profileParts';

/** The fields of a card that the server chose to show. */
export function ProfileDetails({ card, closed = [] }: { card: PublicCard; closed?: ProfilePart[] }) {
    const t = useT();
    const { locale } = usePage().props;
    const date = (value: string) =>
        new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(value),
        );
    const details: [Key, IconName, string | null, ProfilePart][] = [
        ['field.latin_name', 'user', card.latinName, 'card'],
        ['field.pronunciation', 'about', card.pronunciation, 'card'],
        ['field.bio', 'about', card.bio, 'bio'],
        ['field.birth_date', 'birthday', card.birthDate && date(card.birthDate), 'birth_date'],
        ['field.gender', 'gender', card.gender && t(`gender.${card.gender}`), 'gender'],
    ];
    for (const { part, values } of card.details ?? []) {
        details.push([profileParts[part].label, profileParts[part].icon, values.join('; '), part]);
    }
    const shown = details.filter(([, , value]) => value);
    // A closed card closes everything on it.
    const locked = (part: ProfilePart) => closed.includes('card') || closed.includes(part);

    return shown.length === 0 ? (
        <p className="muted">{t('profile.nothing_shared')}</p>
    ) : (
        <dl className="form-stack">
            {shown.map(([label, icon, value, part]) => (
                <div key={label} className="detail">
                    <dt className="muted flex items-center gap-2">
                        <AppIcon name={icon} />
                        {t(label)}
                        {locked(part) && <AppIcon name="lock" size="sm" label={t('profile.only_you')} />}
                    </dt>
                    <dd className="break-words">{value}</dd>
                </div>
            ))}
        </dl>
    );
}
