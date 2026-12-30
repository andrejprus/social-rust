import type { ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { Button } from './ui';

function State({
    icon,
    title,
    text,
    role,
    children,
}: {
    icon: IconName;
    title: string;
    text?: string;
    role?: 'status' | 'alert';
    children?: ReactNode;
}) {
    return (
        <section className="empty" role={role}>
            <AppIcon name={icon} size="lg" className="state-icon" />
            <h2 className="text-lg font-semibold">{title}</h2>
            {text && <p className="muted mx-auto mt-1 max-w-sm">{text}</p>}
            {children && <div className="mt-4 flex flex-wrap justify-center gap-2">{children}</div>}
        </section>
    );
}

export function LoadingState() {
    const t = useT();

    return <State icon="loading" title={t('state.loading')} role="status" />;
}

export function ForbiddenState({ text, children }: { text: string; children?: ReactNode }) {
    const t = useT();

    return (
        <State icon="forbidden" title={t('state.forbidden_title')} text={text}>
            {children}
        </State>
    );
}

export function ErrorState({
    text,
    onRetry,
    busy = false,
    children,
}: {
    text: string;
    onRetry?: () => void;
    /** The retry is running. */
    busy?: boolean;
    children?: ReactNode;
}) {
    const t = useT();

    return (
        <State icon="error" title={t('state.error_title')} text={text} role="alert">
            {onRetry && (
                <Button type="button" icon="refresh" busy={busy} onClick={onRetry}>
                    {t('state.retry')}
                </Button>
            )}
            {children}
        </State>
    );
}

export function SuccessState({ text, children }: { text: string; children?: ReactNode }) {
    const t = useT();

    return (
        <State icon="success" title={t('state.success_title')} text={text} role="status">
            {children}
        </State>
    );
}
