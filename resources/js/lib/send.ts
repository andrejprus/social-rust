/** Data sent and answered without a visit, so that the page stays as it is. */
import { USED } from './session';

export interface Answer<T> {
    status: number;
    data: T | null;
}

/** The answer kept the session going too, unless the request was marked as running by itself. */
function used(response: Response, headers: Record<string, string> = {}) {
    if (response.ok && !headers['X-Background']) window.dispatchEvent(new Event(USED));
}

/** The token the server puts in a cookie for requests of this page. */
const token = () => decodeURIComponent(/(?:^|; )XSRF-TOKEN=([^;]*)/.exec(document.cookie)?.[1] ?? '');

export async function sendJson<T>(
    method: 'POST' | 'PUT' | 'DELETE',
    url: string,
    body: unknown,
    /** Lets the request outlive the page that made it. */
    keepalive = false,
    extra: Record<string, string> = {},
): Promise<Answer<T>> {
    const response = await fetch(url, {
        method,
        keepalive,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': token(),
            ...extra,
        },
        body: JSON.stringify(body),
    });
    const data = (await response.json().catch(() => null)) as T | null;
    used(response, extra);

    return { status: response.status, data };
}

/** Asks for data without a visit. */
export async function getJson<T>(url: string, headers: Record<string, string> = {}): Promise<Answer<T>> {
    const response = await fetch(url, {
        credentials: 'same-origin',
        headers: { Accept: 'application/json', ...headers },
    });
    const data = (await response.json().catch(() => null)) as T | null;
    used(response, headers);

    return { status: response.status, data };
}
