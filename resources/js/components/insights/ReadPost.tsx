import type { ReactNode } from 'react';

import { entrySource } from '../../lib/insights';
import { useReading } from '../../lib/reading';
import { useViewed } from '../../lib/viewed';

/**
 * Around one post opened to be read: counts the opening with the way the reader came, and
 * how far the text is read.
 */
export function ReadPost({
    post,
    mode = 'page',
    children,
}: {
    post: string;
    mode?: 'page' | 'reader';
    children: ReactNode;
}) {
    const ref = useViewed<HTMLDivElement>(post, mode === 'reader' ? 'reader' : entrySource, 'open');
    useReading(ref, post, mode);

    return (
        <div ref={ref} className="form-stack">
            {children}
        </div>
    );
}
