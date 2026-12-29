import { useId } from 'react';

import { useT } from '../lib/i18n';
import type { Audience } from '../types';
import { Icon } from './icons';

export const audiences: Audience[] = ['everyone', 'members', 'only_me'];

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
    const id = useId();

    return (
        <div>
            <label htmlFor={id} className="label">
                {label}
            </label>
            <div className="select">
                <select
                    id={id}
                    name={name}
                    className="input"
                    value={value}
                    onChange={(event) => onChange(event.target.value as Audience)}
                >
                    {audiences.map((audience) => (
                        <option key={audience} value={audience}>
                            {t(`audience.${audience}`)}
                        </option>
                    ))}
                </select>
                <Icon name="chevron-down" />
            </div>
        </div>
    );
}
