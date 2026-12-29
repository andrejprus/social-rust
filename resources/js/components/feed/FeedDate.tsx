import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { When } from '../When';
import { ago } from './display';

/**
 * When a post came out: how long ago, or the date in full. The server and the first render
 * show the day alone, since only the browser knows what time it is for the reader.
 */
export function FeedDate({ at, full }: { at: string; full: boolean }) {
    const { locale } = usePage().props;
    const [local, setLocal] = useState('');
    useEffect(() => setLocal(ago(at, Date.now(), locale)), [at, locale]);

    return full ? (
        <When text="posts.published_on" at={at} time />
    ) : (
        <time dateTime={at}>{local || at.slice(0, 10)}</time>
    );
}
