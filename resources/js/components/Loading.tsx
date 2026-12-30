import { useEffect, useRef, useSyncExternalStore, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { pageLoading, useLatched, type Shape } from '../lib/loading';
import { AppIcon } from './AppIcon';

/** The one spinner. Its text is announced to screen readers. */
export function Spinner({ label }: { label?: string }) {
    const t = useT();

    return (
        <span role="status" className="spinner">
            <AppIcon name="loading" />
            <span className="sr-only">{label ?? t('state.loading')}</span>
        </span>
    );
}

const blocks: Record<Shape, string[]> = {
    form: ['skeleton-title', 'skeleton-label', 'skeleton-field', 'skeleton-label', 'skeleton-field', 'skeleton-button'],
    codes: ['skeleton-label', 'skeleton-label', 'skeleton-label', 'skeleton-label'],
    chip: ['skeleton-chip'],
    mark: ['skeleton-label'],
    list: ['skeleton-row', 'skeleton-card', 'skeleton-card'],
    profile: ['skeleton-cover', 'skeleton-row', 'skeleton-card'],
    post: ['skeleton-row', 'skeleton-card', 'skeleton-label'],
    thread: ['skeleton-row', 'skeleton-label', 'skeleton-row', 'skeleton-label', 'skeleton-button'],
};

/** The one placeholder for content on its way, in the outline of what will come. */
export function Skeleton({ shape }: { shape: Shape }) {
    const t = useT();

    return (
        <div role="status" aria-busy="true" className="skeleton">
            <span className="sr-only">{t('state.loading')}</span>
            {blocks[shape].map((block, index) => (
                <div key={index} aria-hidden="true" className={`skeleton-block ${block}`} />
            ))}
        </div>
    );
}

/** Something being fetched beside a control: a spinner while it runs, a retry when it failed. */
export function Pending({
    busy,
    label,
    error,
    onRetry,
    children,
}: {
    busy: boolean;
    label: string;
    error?: string;
    onRetry?: () => void;
    children?: ReactNode;
}) {
    const t = useT();
    const shown = useLatched(busy);

    if (shown) {
        return (
            <div className="pending muted">
                <Spinner label={label} />
                <span aria-hidden="true">{label}</span>
            </div>
        );
    }
    if (error) {
        return (
            <div role="alert" className="pending field-error">
                <AppIcon name="error" />
                <span>{error}</span>
                {onRetry && (
                    <button type="button" className="link" onClick={onRetry}>
                        <AppIcon name="refresh" />
                        {t('state.retry')}
                    </button>
                )}
            </div>
        );
    }

    return <>{children}</>;
}

/**
 * The content of a page. While another page is being fetched a skeleton covers it; it stays
 * mounted, so a failed or cancelled visit loses nothing that was typed.
 */
export function PageBody({ className = '', children }: { className?: string; children: ReactNode }) {
    const shape = useSyncExternalStore(pageLoading.subscribe, pageLoading.read, pageLoading.server);
    const body = useRef<HTMLDivElement>(null);
    const covered = useRef(false);

    useEffect(() => {
        // A field that asked for focus could not take it while covered.
        if (!shape && covered.current && document.activeElement === document.body) {
            body.current?.querySelector<HTMLElement>('[data-autofocus]')?.focus();
        }
        covered.current = shape !== null;
    }, [shape]);

    return (
        <>
            {shape && <Skeleton shape={shape} />}
            <div ref={body} className={`stack ${className}`} hidden={shape !== null}>
                {children}
            </div>
        </>
    );
}
