import { useEffect, useId, useRef, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Button } from '../ui';
import { byHour, type Rollup } from './rollups';
import type { FeedItem } from './types';

const clock = (hour: number) => `${String(hour).padStart(2, '0')}:00`;

/**
 * A summary of several posts. Opened, it starts from the first of them and goes on hour by
 * hour. Small corrections are not told of; those their authors call large are counted.
 */
export function FeedRollup({
    rollup,
    zone,
    open,
    onToggle,
    card,
    gone = {},
}: {
    rollup: Rollup;
    zone: string;
    open: boolean;
    onToggle: () => void;
    card: (item: FeedItem) => ReactNode;
    /** Posts withdrawn since the list was read. */
    gone?: Record<string, number>;
}) {
    const t = useT();
    const id = useId();
    const body = useRef<HTMLDivElement>(null);
    // Opened by the reader, the summary takes them to its first post; restored, it stays put.
    const asked = useRef(false);
    useEffect(() => {
        if (!open || !asked.current) return;
        asked.current = false;
        body.current?.querySelector<HTMLElement>('[data-post]')?.focus();
    }, [open]);
    // Withdrawn posts are no longer counted; opened, each leaves its place behind.
    const left = rollup.items.filter((item) => !(item.id in gone));
    const corrected = left.filter((item) => item.corrected).length;
    const [first] = rollup.items;

    return (
        <section
            className="feed-rollup form-stack"
            aria-labelledby={id}
            data-holds={open ? undefined : left.map((item) => item.id).join(' ')}
        >
            <div className="card-body form-stack">
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name={rollup.night ? 'moon' : 'calendar'} />
                    {rollup.night ? t('feed.rollup_night') : t('feed.rollup_day', { name: first.post.author.name })}
                </h2>
                <p className="muted">
                    {left.length === 0 ? t('feed.gone') : t('feed.rollup_count', { count: left.length })}
                    {corrected > 0 && ` · ${t('feed.rollup_corrected', { count: corrected })}`}
                </p>
                <Button
                    type="button"
                    variant="secondary"
                    icon={open ? 'collapse' : 'expand'}
                    aria-expanded={open}
                    aria-controls={`${id}-posts`}
                    onClick={() => {
                        asked.current = !open;
                        onToggle();
                    }}
                >
                    {t(open ? 'feed.rollup_close' : 'feed.rollup_open')}
                </Button>
            </div>
            <div ref={body} id={`${id}-posts`} className="form-stack" hidden={!open}>
                {open &&
                    byHour(rollup.items, zone).map(({ hour, items }) => (
                        <div key={`${hour}:${items[0].id}`} className="form-stack">
                            <h3 className="feed-boundary">
                                <AppIcon name="clock" />
                                {clock(hour)}
                            </h3>
                            {items.map(card)}
                        </div>
                    ))}
            </div>
        </section>
    );
}
