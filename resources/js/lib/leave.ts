import { router } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

/**
 * Asks before what is typed would be dropped: by a link, by closing or reloading the page, and
 * by Back or Forward, which swap the page without a visit that could be refused.
 */
export function useLeaveGuard(
    unsaved: React.RefObject<boolean>,
    leaving: React.RefObject<boolean>,
    ask: (to: string) => void,
) {
    const asking = useRef(ask);
    asking.current = ask;

    useEffect(() => {
        // The history entry of this page, to put back when Back or Forward would leave it.
        let here = { url: window.location.href, state: window.history.state as unknown };
        const blocks = () => unsaved.current && !leaving.current;
        const warn = (event: BeforeUnloadEvent) => {
            if (blocks()) event.preventDefault();
        };
        // Runs ahead of the router's own listener, which is not a capturing one.
        const back = (event: PopStateEvent) => {
            const to = window.location.href;
            if (!blocks() || new URL(to).pathname === new URL(here.url).pathname) return;
            event.stopImmediatePropagation();
            window.history.pushState(here.state, '', here.url);
            asking.current(to);
        };
        window.addEventListener('beforeunload', warn);
        window.addEventListener('popstate', back, true);
        const stopNoting = router.on('navigate', () => {
            here = { url: window.location.href, state: window.history.state };
        });
        const stop = router.on('before', (event) => {
            const { method, url, prefetch } = event.detail.visit;
            const away = url.pathname !== window.location.pathname;
            if (method !== 'get' || prefetch || !away || !blocks()) return;
            asking.current(url.href);

            return false;
        });

        return () => {
            window.removeEventListener('beforeunload', warn);
            window.removeEventListener('popstate', back, true);
            stopNoting();
            stop();
        };
    }, [unsaved, leaving]);
}
