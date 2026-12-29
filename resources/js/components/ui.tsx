import { usePage } from '@inertiajs/react';
import { useId, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode } from 'react';

import type { User } from '../types';

const variants = {
    primary: 'btn btn-primary',
    success: 'btn btn-success',
    secondary: 'btn btn-secondary',
    danger: 'btn btn-danger',
};

export const buttonClass = (variant: keyof typeof variants = 'primary') => variants[variant];

export function Button({
    variant = 'primary',
    className = '',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants }) {
    return <button type="submit" className={`${variants[variant]} ${className}`} {...props} />;
}

export function ErrorText({ children }: { children?: string }) {
    return children ? (
        <p role="alert" className="field-error">
            {children}
        </p>
    ) : null;
}

export function Field({
    label,
    error,
    hideLabel = false,
    ...props
}: InputHTMLAttributes<HTMLInputElement> & { label: string; error?: string; hideLabel?: boolean }) {
    const id = useId();

    return (
        <div>
            <label htmlFor={id} className={hideLabel ? 'sr-only' : 'label'}>
                {label}
            </label>
            <input
                id={id}
                className="input"
                placeholder={hideLabel ? label : undefined}
                aria-invalid={error ? true : undefined}
                {...props}
            />
            <ErrorText>{error}</ErrorText>
        </div>
    );
}

export function Status() {
    const { status } = usePage().props;

    return status ? (
        <p role="status" className="alert-success">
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

export function EmptyState({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
    return (
        <section className="empty">
            <h2 className="text-lg font-semibold">{title}</h2>
            <p className="muted mx-auto mt-1 max-w-sm">{text}</p>
            {children}
        </section>
    );
}
