import { usePage } from '@inertiajs/react';
import { useId, type ButtonHTMLAttributes, type InputHTMLAttributes, type ReactNode } from 'react';

import type { User } from '../types';

export function Card({ children, className = '' }: { children: ReactNode; className?: string }) {
    return (
        <section
            className={`rounded-xl bg-white shadow-sm ring-1 ring-black/5 dark:bg-zinc-900 dark:ring-white/10 ${className || 'p-4'}`}
        >
            {children}
        </section>
    );
}

const variants = {
    primary: 'bg-orange-700 text-white hover:bg-orange-800',
    success: 'bg-emerald-700 text-white hover:bg-emerald-800',
    secondary: 'bg-zinc-200 text-zinc-900 hover:bg-zinc-300 dark:bg-zinc-700 dark:text-zinc-100 dark:hover:bg-zinc-600',
    danger: 'bg-red-700 text-white hover:bg-red-800',
};

export const buttonClass = (variant: keyof typeof variants = 'primary') =>
    `inline-flex min-h-11 items-center justify-center rounded-lg px-4 text-sm font-semibold transition focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-orange-600 disabled:opacity-60 ${variants[variant]}`;

export function Button({
    variant = 'primary',
    className = '',
    ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: keyof typeof variants }) {
    return <button type="submit" className={`${buttonClass(variant)} ${className}`} {...props} />;
}

export const inputClass =
    'min-h-11 w-full rounded-lg border border-zinc-300 bg-white px-3 text-base text-zinc-900 outline-none focus:border-orange-600 focus:ring-2 focus:ring-orange-600/30 dark:border-zinc-700 dark:bg-zinc-800 dark:text-zinc-100';

export const linkClass = 'text-sm font-medium text-orange-700 hover:underline dark:text-orange-400';

export const mutedClass = 'text-sm text-zinc-600 dark:text-zinc-400';

export function ErrorText({ children }: { children?: string }) {
    return children ? (
        <p role="alert" className="mt-1 text-sm text-red-700 dark:text-red-400">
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
            <label htmlFor={id} className={hideLabel ? 'sr-only' : 'mb-1 block text-sm font-medium'}>
                {label}
            </label>
            <input
                id={id}
                className={inputClass}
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
        <p
            role="status"
            className="rounded-lg bg-emerald-100 px-3 py-2 text-sm text-emerald-900 dark:bg-emerald-950 dark:text-emerald-200"
        >
            {status}
        </p>
    ) : null;
}

export function Avatar({ user, className = 'h-10 w-10 text-sm' }: { user: User; className?: string }) {
    return user.avatarUrl ? (
        <img src={user.avatarUrl} alt="" className={`shrink-0 rounded-full object-cover ${className}`} />
    ) : (
        <span
            aria-hidden="true"
            className={`flex shrink-0 items-center justify-center rounded-full bg-orange-200 font-bold text-orange-900 ${className}`}
        >
            {user.firstName.charAt(0)}
            {user.lastName.charAt(0)}
        </span>
    );
}

export function EmptyState({ title, text, children }: { title: string; text: string; children?: ReactNode }) {
    return (
        <Card className="px-4 py-10 text-center">
            <h2 className="text-lg font-semibold">{title}</h2>
            <p className={`mx-auto mt-1 max-w-sm ${mutedClass}`}>{text}</p>
            {children}
        </Card>
    );
}
