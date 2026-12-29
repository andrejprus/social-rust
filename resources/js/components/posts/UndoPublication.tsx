import { router, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { Button, ErrorText } from '../ui';

/** Takes a fresh publication back into a draft, for as long as the server still allows it. */
export function UndoPublication({ post, until }: { post: string; until: string }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'undo'>();
    // Unknown until the browser has run, so the server and the first render match.
    const [left, setLeft] = useState<number | null>(null);

    useEffect(() => {
        const tick = () => setLeft(Math.max(0, Math.ceil((new Date(until).getTime() - Date.now()) / 1000)));
        tick();
        const timer = window.setInterval(tick, 1000);

        return () => window.clearInterval(timer);
    }, [until]);

    if (left === 0) return <ErrorText>{errors.undo}</ErrorText>;

    return (
        <div>
            <Button
                type="button"
                variant="secondary"
                icon="undo"
                busy={action.running === 'undo'}
                onClick={() => router.delete(`/posts/${post}/publication`, action.track('undo'))}
            >
                {left === null ? t('posts.undo') : t('posts.undo_seconds', { seconds: left })}
            </Button>
            <ErrorText>{errors.undo}</ErrorText>
        </div>
    );
}
