import { useT } from '../lib/i18n';
import type { CircleSummary } from '../types';
import type { IconName } from './AppIcon';
import { Checkbox } from './Choice';
import { Select } from './Select';

export type ListAudience = 'members' | 'friends' | 'circles' | 'only_me';

export interface ListRule {
    audience: ListAudience;
    circles: number[];
}

const icons: Record<ListAudience, IconName> = {
    members: 'groups',
    friends: 'friends',
    circles: 'circles',
    only_me: 'lock',
};

/** Who may see a list of people: an audience, and which circles when that is the choice. */
export function ListAudienceFields({
    label,
    name,
    audience,
    chosen,
    circles,
    onAudience,
    onCircles,
    error,
}: {
    label: string;
    name: string;
    audience: ListAudience;
    chosen: number[];
    circles: CircleSummary[];
    onAudience: (audience: ListAudience) => void;
    onCircles: (circles: number[]) => void;
    error?: string;
}) {
    const t = useT();
    // Empty circles are not offered, but one chosen before stays visible.
    const offered = circles.filter((circle) => circle.count > 0 || chosen.includes(circle.id));

    return (
        <>
            <Select
                label={label}
                name={`${name}_audience`}
                icon={icons[audience]}
                value={audience}
                options={(Object.keys(icons) as ListAudience[]).map((value) => ({
                    value,
                    label: t(`audience.${value}`),
                    icon: icons[value],
                }))}
                onChange={(value) => onAudience(value as ListAudience)}
                error={error}
            />
            {audience === 'circles' && (
                <fieldset>
                    <legend className="label">{t('circles.share_with')}</legend>
                    {offered.length === 0 ? (
                        <p className="muted">{t('circles.share_none')}</p>
                    ) : (
                        offered.map((circle) => (
                            <Checkbox
                                key={circle.id}
                                label={circle.name}
                                checked={chosen.includes(circle.id)}
                                onChange={(event) =>
                                    onCircles(
                                        event.target.checked
                                            ? [...chosen, circle.id]
                                            : chosen.filter((id) => id !== circle.id),
                                    )
                                }
                            />
                        ))
                    )}
                </fieldset>
            )}
        </>
    );
}
