import { useT } from '../lib/i18n';
import type { Audience } from '../types';
import type { IconName } from './AppIcon';
import { Select } from './Select';

export const audiences: Audience[] = ['everyone', 'members', 'only_me'];

const icons: Record<Audience, IconName> = { everyone: 'everyone', members: 'friends', only_me: 'lock' };

export function AudienceSelect({
    label,
    name,
    value,
    onChange,
}: {
    label: string;
    name: string;
    value: Audience;
    onChange: (value: Audience) => void;
}) {
    const t = useT();

    return (
        <Select
            label={label}
            name={name}
            icon={icons[value]}
            value={value}
            options={audiences.map((audience) => ({
                value: audience,
                label: t(`audience.${audience}`),
                icon: icons[audience],
            }))}
            onChange={(next) => onChange(next as Audience)}
        />
    );
}
