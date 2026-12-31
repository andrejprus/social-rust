/**
 * A request refused because the page or the session grew old. The screen is left as it is, so
 * nothing typed is lost, and the person is told how to send it again.
 */
import { pageProgress } from './visits';
import { toast } from './toast';

/** Sent with a change while the page on screen belongs to a signed-in account. */
export const SIGNED_IN = 'X-Signed-In';

/**
 * Said on the window when the session, or the page that belongs to it, is over. The screen stays,
 * so whatever holds a secret empties itself.
 */
export const SESSION_ENDED = 'session:ended';

export function sessionEnded() {
    // There is nothing on screen to empty where there is no window.
    if (typeof window !== 'undefined') window.dispatchEvent(new Event(SESSION_ENDED));
}

export function signedOut() {
    sessionEnded();
    toast('error.signed_out', 'error', () => window.open('/login', '_blank', 'noopener'), {
        label: 'nav.login',
        icon: 'login',
    });
}

/** Asks for the page again, which brings a new token with it, without redrawing anything. */
export async function renewPage() {
    // The line at the top of the page: there is no control to spin and nothing to redraw.
    pageProgress.start();
    try {
        const response = await fetch(window.location.href, {
            credentials: 'same-origin',
            headers: { Accept: 'text/html' },
        });
        // Sent on to the login page from somewhere else; a guest already there lost nothing.
        if (new URL(response.url).pathname === '/login' && window.location.pathname !== '/login') signedOut();
        else toast('error.refreshed');
    } catch {
        toast('error.network', 'error', () => void renewPage());
    } finally {
        pageProgress.finish();
    }
}

export function stalePage() {
    sessionEnded();
    toast('error.stale_page', 'error', () => void renewPage(), { label: 'error.refresh', icon: 'refresh' });
}

/** Whether the answer says the page or the session was too old, telling the person if it does. */
export function expired(headers: Record<string, unknown>) {
    if (headers['x-csrf-error'] === 'token-mismatch') stalePage();
    else if (headers['x-session-expired']) signedOut();
    else return false;

    return true;
}
