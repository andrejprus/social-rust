import { useT, type Key } from '../../lib/i18n';
import { Checkbox, Switch } from '../Choice';
import { Select } from '../Select';
import { ErrorText, Field } from '../ui';

export interface SetDescription {
    name: string;
    section: string;
    post_types: string[];
    allows_multiple: boolean;
}

/** What a set says of itself: its name, the topic and kinds of post it is for. */
export function SetFields({
    data,
    errors,
    topics,
    kinds,
    onChange,
}: {
    data: SetDescription;
    errors: Partial<Record<keyof SetDescription, string>>;
    topics: string[];
    kinds: string[];
    onChange: (change: Partial<SetDescription>) => void;
}) {
    const t = useT();

    return (
        <>
            <Field
                label={t('reaction_sets.name')}
                icon="edit"
                name="name"
                value={data.name}
                maxLength={60}
                error={errors.name}
                onChange={(event) => onChange({ name: event.target.value })}
            />
            <Select
                label={t('reaction_sets.section')}
                name="section"
                icon="list"
                value={data.section}
                options={[
                    { value: '', label: t('reaction_sets.any_section'), icon: 'sections' },
                    ...topics.map((topic) => ({
                        value: topic,
                        label: t(`interest.${topic}` as Key),
                        icon: 'list' as const,
                    })),
                ]}
                error={errors.section}
                onChange={(section) => onChange({ section })}
            />
            <fieldset>
                <legend className="font-semibold">{t('reaction_sets.kinds')}</legend>
                {kinds.map((kind) => (
                    <Checkbox
                        key={kind}
                        label={t(`reaction_sets.kind_${kind}` as Key)}
                        checked={data.post_types.includes(kind)}
                        onChange={(event) =>
                            onChange({
                                post_types: event.target.checked
                                    ? [...data.post_types, kind]
                                    : data.post_types.filter((other) => other !== kind),
                            })
                        }
                    />
                ))}
                <ErrorText>{errors.post_types}</ErrorText>
            </fieldset>
            <Switch
                label={t('reaction_sets.multiple')}
                icon="success"
                checked={data.allows_multiple}
                onChange={(event) => onChange({ allows_multiple: event.target.checked })}
            />
        </>
    );
}
