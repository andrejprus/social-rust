import { useId, type InputHTMLAttributes } from 'react';

import { AppIcon, type IconName } from './AppIcon';
import { ErrorText, errorId } from './FieldShell';

type ChoiceProps = Omit<InputHTMLAttributes<HTMLInputElement>, 'type'> & {
    label: string;
    error?: string;
    icon?: IconName;
};

/** A native control underneath keeps forms, autofill and assistive technology working. */
function Toggle({ label, error, icon, kind, ...props }: ChoiceProps & { kind: 'checkbox' | 'switch' }) {
    const id = useId();

    return (
        <div>
            <label className="check">
                <span className={kind}>
                    <input
                        type="checkbox"
                        role={kind === 'switch' ? 'switch' : undefined}
                        aria-invalid={error ? true : undefined}
                        aria-describedby={error ? errorId(id) : undefined}
                        {...props}
                    />
                    {kind === 'checkbox' && <AppIcon name="check" />}
                </span>
                {icon && <AppIcon name={icon} />}
                {label}
            </label>
            <ErrorText id={errorId(id)}>{error}</ErrorText>
        </div>
    );
}

export function Checkbox(props: ChoiceProps) {
    return <Toggle kind="checkbox" {...props} />;
}

export function Switch(props: ChoiceProps) {
    return <Toggle kind="switch" {...props} />;
}

export function RadioGroup({
    label,
    name,
    value,
    options,
    onChange,
    error,
}: {
    label: string;
    name: string;
    value: string;
    options: { value: string; label: string; icon?: IconName; disabled?: boolean }[];
    onChange: (value: string) => void;
    error?: string;
}) {
    const id = useId();

    return (
        <fieldset aria-invalid={error ? true : undefined} aria-describedby={error ? errorId(id) : undefined}>
            <legend className="label">{label}</legend>
            {options.map((option) => (
                <label key={option.value} className="check">
                    <span className="radio">
                        <input
                            type="radio"
                            name={name}
                            value={option.value}
                            checked={value === option.value}
                            disabled={option.disabled}
                            onChange={() => onChange(option.value)}
                        />
                    </span>
                    {option.icon && <AppIcon name={option.icon} />}
                    {option.label}
                </label>
            ))}
            <ErrorText id={errorId(id)}>{error}</ErrorText>
        </fieldset>
    );
}
