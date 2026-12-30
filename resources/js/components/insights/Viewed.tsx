import type { ReactNode } from 'react';

import type { Source } from '../../lib/insights';
import { useViewed } from '../../lib/viewed';

/** Counts the views of the post shown inside, for its author's statistics. */
export function Viewed({
    post,
    source,
    className,
    children,
}: {
    post: string;
    source: Source;
    className?: string;
    children: ReactNode;
}) {
    const ref = useViewed<HTMLDivElement>(post, source);

    return (
        <div ref={ref} className={className}>
            {children}
        </div>
    );
}
