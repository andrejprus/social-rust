import type { ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';

export const errorId = (id: string) => `${id}-error`;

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
    children,
}: {
    id: string;
    label: string;
    error?: string;
    hideLabel?: boolean;
    children: ReactNode;
}) {
    return (
        <div>
            <label id={`${id}-label`} htmlFor={id} className={hideLabel ? 'sr-only' : 'label'}>
                {label}
            </label>
            {children}
            <ErrorText id={errorId(id)}>{error}</ErrorText>
        </div>
    );
}

export function ClearButton({ label, onClick }: { label: string; onClick: () => void }) {
    const t = useT();

    return (
        <button type="button" className="control-button" aria-label={t('field.clear', { label })} onClick={onClick}>
            <AppIcon name="clear" />
        </button>
    );
}
