import type { PersonSummary } from '../types';
import { Checkbox } from './Choice';

/** Several people chosen at once. */
export function PickList({
    label,
    people,
    selected,
    onChange,
}: {
    label: string;
    people: PersonSummary[];
    selected: number[];
    onChange: (selected: number[]) => void;
}) {
    return (
        <fieldset>
            <legend className="label">{label}</legend>
            <ul className="rows pick-list">
                {people.map((person) => (
                    <li key={person.id}>
                        <Checkbox
                            label={`${person.name} (@${person.handle})`}
                            checked={selected.includes(person.id)}
                            onChange={(event) =>
                                onChange(
                                    event.target.checked
                                        ? [...selected, person.id]
                                        : selected.filter((id) => id !== person.id),
                                )
                            }
                        />
                    </li>
                ))}
            </ul>
        </fieldset>
    );
}
