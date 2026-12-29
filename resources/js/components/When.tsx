import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { useT, type Key } from '../lib/i18n';

/**
 * A moment inside a sentence with `:date`, in the reader's own time zone. The server and the
 * first render show the UTC day, since only the browser knows the zone. `time` adds the hour.
 */
export function When({ text, at, time = false }: { text: Key; at: string; time?: boolean }) {
    const t = useT();
    const { locale } = usePage().props;
    const [local, setLocal] = useState('');

    useEffect(() => {
        setLocal(
            new Intl.DateTimeFormat(locale.replace('_', '-'), {
                dateStyle: 'medium',
                timeStyle: time ? 'short' : undefined,
            }).format(new Date(at)),
        );
    }, [at, locale, time]);

    return <time dateTime={at}>{t(text, { date: local || at.slice(0, 10) })}</time>;
}
