import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';

/** The reference of statuses: each has its own shape and words, so colour is never the only sign. */
export const statuses = {
    success: { icon: 'success', tone: 'status-ok' },
    error: { icon: 'error', tone: 'status-danger' },
    pending: { icon: 'pending', tone: 'status-quiet' },
    forbidden: { icon: 'forbidden', tone: 'status-danger' },
    restricted: { icon: 'lock', tone: 'status-quiet' },
    online: { icon: 'online', tone: 'status-ok' },
    offline: { icon: 'offline', tone: 'status-danger' },
    planned: { icon: 'planned', tone: 'status-warn' },
} satisfies Record<string, { icon: IconName; tone: string }>;

export type StatusName = keyof typeof statuses;

export function StatusBadge({ status, className = '' }: { status: StatusName; className?: string }) {
    const t = useT();
    const { icon, tone } = statuses[status];

    return (
        <span className={`status ${tone} ${className}`}>
            <AppIcon name={icon} size="sm" />
            {t(`status.${status}`)}
        </span>
    );
}
