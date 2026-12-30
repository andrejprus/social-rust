import { router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { sendJson } from '../lib/send';
import { useT } from '../lib/i18n';
import { openChannel, phaseOf, type Deadlines, type Message } from '../lib/session';
import { Dialog } from './Dialog';
import { Button } from './ui';

/** How often the time left is looked at. */
const TICK_MS = 15_000;

/**
 * Warns before the session ends and offers to keep it. The times are reckoned from the last
 * answer of the server in any tab, so a warning is early rather than late.
 */
export function SessionWatch() {
    const t = useT();
    const { session, user } = usePage().props;
    const times = useRef<{ idle: number | null; idleAt: number | null; endsAt: number } | null>(null);
    const channel = useRef<BroadcastChannel | null>(null);
    const [state, setState] = useState<ReturnType<typeof phaseOf> | null>(null);
    const [closed, setClosed] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const account = user?.id ?? 0;

    const look = () => {
        const now = times.current;
        setState(now ? phaseOf(Date.now(), now.idleAt, now.endsAt, now.idle) : null);
    };
    const used = () => {
        const now = times.current;
        if (now?.idle) now.idleAt = Date.now() + now.idle * 1000;
        look();
    };
    const take = (next: Deadlines) => {
        times.current = {
            idle: next.idle,
            idleAt: next.idle === null ? null : Date.now() + next.idle * 1000,
            endsAt: Date.now() + next.ends * 1000,
        };
        look();
    };

    useEffect(() => {
        if (session) take(session);
        // `take` reads only refs and sets state.
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [session]);

    useEffect(() => {
        channel.current = openChannel();
        if (channel.current) {
            channel.current.onmessage = ({ data }: MessageEvent<Message>) => {
                if (data.type === 'alive' && data.account === account) used();
            };
        }
        const timer = window.setInterval(look, TICK_MS);
        document.addEventListener('visibilitychange', look);
        const stop = router.on('success', () => {
            used();
            channel.current?.postMessage({ type: 'alive', account });
        });

        return () => {
            stop();
            window.clearInterval(timer);
            document.removeEventListener('visibilitychange', look);
            channel.current?.close();
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [account]);

    const extend = async () => {
        setBusy(true);
        const answer = await sendJson<Deadlines>('POST', '/settings/sessions/current/extension', {}).catch(() => null);
        setBusy(false);
        if (answer?.data && typeof answer.data.ends === 'number') {
            take(answer.data);
            channel.current?.postMessage({ type: 'alive', account });
        } else if (answer) {
            setState({ phase: 'over', absolute: false, minutes: 1 });
        }
    };

    if (!account || !state || state.phase === 'ok') return null;
    const shown = `${state.phase}:${state.absolute}`;
    const close = () => setClosed(shown);
    const [title, text] =
        state.phase === 'over'
            ? [t('session.over_title'), t('session.over_text')]
            : state.absolute
              ? [t('session.last_title'), t('session.last_text', { minutes: state.minutes })]
              : [t('session.soon_title'), t('session.soon_text', { minutes: state.minutes })];

    return (
        <Dialog open={closed !== shown} title={title} icon="clock" onClose={close}>
            <p className="muted" role="status">
                {text}
            </p>
            <div className="flex flex-wrap justify-end gap-2">
                <Button type="button" variant="secondary" icon="clear" onClick={close}>
                    {t('session.close')}
                </Button>
                {state.phase === 'over' && (
                    // The address is asked for again, so signing in leads back here.
                    <Button type="button" icon="login" onClick={() => window.location.reload()}>
                        {t('session.login_again')}
                    </Button>
                )}
                {state.phase === 'soon' && !state.absolute && (
                    <Button type="button" icon="refresh" busy={busy} onClick={() => void extend()}>
                        {t('session.stay')}
                    </Button>
                )}
            </div>
        </Dialog>
    );
}
