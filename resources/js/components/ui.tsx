import { usePage } from '@inertiajs/react';
import {
    useId,
    useRef,
    useState,
    type ButtonHTMLAttributes,
    type InputHTMLAttributes,
    type ReactNode,
    type Ref,
    type TextareaHTMLAttributes,
} from 'react';

import { clearControl } from '../lib/control';
import { useLatched } from '../lib/loading';
import type { User } from '../types';
import { AppIcon, type IconName } from './AppIcon';
import { ClearButton, describedBy, errorId, FieldShell } from './FieldShell';
import { Spinner } from './Loading';

export { ErrorText } from './FieldShell';

const variants = {
    primary: 'btn btn-primary',
    secondary: 'btn btn-secondary',
    danger: 'btn btn-danger',
    link: 'link cursor-pointer',
};

export const buttonClass = (variant: keyof typeof variants = 'primary') => variants[variant];

export function Button({
    variant = 'primary',
    icon,
    busy = false,
    disabled,
    className = '',
    children,
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & {
    variant?: keyof typeof variants;
    icon?: IconName;
    /** The action it started is running. */
    busy?: boolean;
    ref?: Ref<HTMLButtonElement>;
}) {
    const spinning = useLatched(busy);

    // The spinner takes the place of the icon, or covers the text, so the width stays.
    return (
        <button
            type="submit"
            className={`${variants[variant]} ${spinning && !icon ? 'btn-covered' : ''} ${className}`}
            disabled={disabled || busy}
            aria-busy={busy || undefined}
            {...props}
        >
            {icon && (spinning ? <Spinner /> : <AppIcon name={icon} />)}
            {children}
            {spinning && !icon && <Spinner />}
        </button>
    );
}

interface TextProps {
    label: string;
    error?: string;
    hideLabel?: boolean;
    /** Every input says what it takes with an icon in front. */
    icon: IconName;
}

type Value = InputHTMLAttributes<HTMLInputElement>['value'];

/** Tracks whether a text control holds something, controlled or not. */
function useFilled(value: Value, defaultValue: Value) {
    const [typed, setTyped] = useState<Value>(defaultValue);
    const current = value ?? typed ?? '';

    return [typeof current === 'number' || current.length > 0, setTyped] as const;
}

export function Field({
    label,
    error,
    hideLabel = false,
    icon,
    hint,
    invalid = false,
    onInput,
    ...props
}: InputHTMLAttributes<HTMLInputElement> &
    TextProps & {
        hint?: ReactNode;
        /** Wrong, with the reason said elsewhere. */
        invalid?: boolean;
    }) {
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const [filled, setTyped] = useFilled(props.value, props.defaultValue);

    return (
        <FieldShell id={id} label={label} error={error} hideLabel={hideLabel} hint={hint}>
            <div className="control">
                <AppIcon name={icon} className="control-icon" />
                <input
                    ref={input}
                    id={id}
                    className="input"
                    placeholder={hideLabel ? label : undefined}
                    aria-invalid={error || invalid ? true : undefined}
                    aria-describedby={describedBy(id, hint, error)}
                    onInput={(event) => {
                        setTyped(event.currentTarget.value);
                        onInput?.(event);
                    }}
                    {...props}
                />
                {filled && !props.disabled && !props.readOnly && (
                    <ClearButton label={label} onClick={() => clearControl(input.current)} />
                )}
            </div>
        </FieldShell>
    );
}

export function TextArea({
    label,
    error,
    hideLabel = false,
    icon,
    onInput,
    ...props
}: TextareaHTMLAttributes<HTMLTextAreaElement> & TextProps) {
    const id = useId();
    const input = useRef<HTMLTextAreaElement>(null);
    const [filled, setTyped] = useFilled(props.value, props.defaultValue);

    return (
        <FieldShell id={id} label={label} error={error} hideLabel={hideLabel}>
            <div className="control control-area">
                <AppIcon name={icon} className="control-icon" />
                <textarea
                    ref={input}
                    id={id}
                    rows={4}
                    className="input"
                    placeholder={hideLabel ? label : undefined}
                    aria-invalid={error ? true : undefined}
                    aria-describedby={error ? errorId(id) : undefined}
                    onInput={(event) => {
                        setTyped(event.currentTarget.value);
                        onInput?.(event);
                    }}
                    {...props}
                />
                {filled && !props.disabled && !props.readOnly && (
                    <ClearButton label={label} onClick={() => clearControl(input.current)} />
                )}
            </div>
        </FieldShell>
    );
}

export function Status() {
    const { status } = usePage().props;

    return status ? (
        <p role="status" className="alert-success">
            <AppIcon name="success" />
            {status}
        </p>
    ) : null;
}

export function Avatar({
    user,
    className = '',
}: {
    user: Pick<User, 'name' | 'avatarUrl'> & { firstName?: string; lastName?: string };
    className?: string;
}) {
    // A public card carries only the full name.
    const words = user.firstName ? [user.firstName, user.lastName ?? ''] : (user.name ?? '').split(' ');
    const initials = (words[0]?.charAt(0) ?? '') + (words.length > 1 ? (words.at(-1)?.charAt(0) ?? '') : '');

    return user.avatarUrl ? (
        <img src={user.avatarUrl} alt="" className={`avatar ${className}`} />
    ) : (
        <span aria-hidden="true" className={`avatar ${className}`}>
            {initials}
        </span>
    );
}

export function EmptyState({
    title,
    text,
    icon = 'empty',
    children,
}: {
    title: string;
    text: string;
    icon?: IconName;
    children?: ReactNode;
}) {
    return (
        <section className="empty">
            <AppIcon name={icon} size="lg" className="state-icon" />
            <h2 className="text-lg font-semibold">{title}</h2>
            <p className="muted mx-auto mt-1 max-w-sm">{text}</p>
            {children}
        </section>
    );
}
