import { router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { sessionEnded } from '../lib/expired';
import { sendJson } from '../lib/send';
import { useT } from '../lib/i18n';
import { openChannel, phaseOf, USED, type Deadlines, type Message } from '../lib/session';
import { toast } from '../lib/toast';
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
        const next = now ? phaseOf(Date.now(), now.idleAt, now.endsAt, now.idle) : null;
        // A warning that was closed is over with its deadline; the next one shows again.
        if (next?.phase === 'ok') setClosed(null);
        setState(next);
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
        const answered = () => {
            used();
            channel.current?.postMessage({ type: 'alive', account });
        };
        const stop = router.on('success', answered);
        window.addEventListener(USED, answered);

        return () => {
            stop();
            window.removeEventListener(USED, answered);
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
        if (answer?.status === 200 && typeof answer.data?.ends === 'number') {
            take(answer.data);
            channel.current?.postMessage({ type: 'alive', account });
        } else if (!answer) {
            toast('error.network', 'error', () => void extend());
        } else if ([200, 401, 404].includes(answer.status)) {
            // Refused, or sent to the sign-in page: there is no session left to keep.
            setState({ phase: 'over', absolute: false, minutes: 1 });
        } else {
            toast(answer.status === 429 ? 'error.429' : 'error.503', 'error');
        }
    };

    const over = state?.phase === 'over';
    useEffect(() => {
        if (over) sessionEnded();
    }, [over]);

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
