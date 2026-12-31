import type { ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';

export const errorId = (id: string) => `${id}-error`;
export const hintId = (id: string) => `${id}-hint`;

/** What `aria-describedby` of a control names: its hint, then what is wrong with it. */
export const describedBy = (id: string, hint: ReactNode, error?: string) =>
    [hint && hintId(id), error && errorId(id)].filter(Boolean).join(' ') || undefined;

export function ErrorText({ id, children }: { id?: string; children?: string }) {
    return children ? (
        <p id={id} role="alert" className="field-error">
            <AppIcon name="error" />
            {children}
        </p>
    ) : null;
}

/** The label above a control and its own validation message below. */
export function FieldShell({
    id,
    label,
    error,
    hideLabel = false,
    hint,
    children,
}: {
    id: string;
    label: string;
    error?: string;
    hideLabel?: boolean;
    /** What to know before typing, read out with the control. */
    hint?: ReactNode;
    children: ReactNode;
}) {
    return (
        <div>
            <label id={`${id}-label`} htmlFor={id} className={hideLabel ? 'sr-only' : 'label'}>
                {label}
            </label>
            {hint && (
                <p id={hintId(id)} className="muted mb-1.5">
                    {hint}
                </p>
            )}
            {children}
            <ErrorText id={errorId(id)}>{error}</ErrorText>
        </div>
    );
}

export function ClearButton({ label, onClick }: { label: string; onClick: () => void }) {
    const t = useT();

    return <IconButton icon="clear" label={t('field.clear', { label })} align="end" onClick={onClick} />;
}
