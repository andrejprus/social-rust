/*
 * Push notifications and nothing else: no request of a page passes through here and nothing is
 * kept. Every word comes with the push.
 */
'use strict';

const SNOOZE_MINUTES = 60;

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));

/** A path of this application, never another site. */
const local = (path) =>
    typeof path === 'string' && path.startsWith('/') && !path.startsWith('//') && !path.includes('\\') ? path : null;

const windows = () => self.clients.matchAll({ type: 'window', includeUncontrolled: true });

const where = (client) => {
    const url = new URL(client.url);
    return url.pathname + url.search;
};

/** A change sent as the page would send it. A failure is left: the list still holds the event. */
const change = (method, url, body) =>
    fetch(url, {
        method,
        credentials: 'same-origin',
        redirect: 'manual',
        headers: { Accept: 'application/json', 'Content-Type': 'application/json' },
        body: JSON.stringify(body ?? {}),
    }).catch(() => undefined);

/** A slow or failed receipt never holds up the alert: the two run beside each other. */
const arrived = (data) =>
    Promise.all([
        alert(data),
        data.receipt ? change('POST', '/notifications/push/receipts', { receipt: data.receipt }) : undefined,
    ]);

async function alert(data) {
    const open = await windows();
    open.forEach((client) => client.postMessage({ type: 'push' }));
    // What is being looked at needs no alert. Only a focused window may stand in for one.
    if (data.target && open.some((client) => client.focused && where(client) === data.target)) return;
    await self.registration.showNotification(String(data.title ?? ''), {
        body: String(data.body ?? ''),
        icon: local(data.icon) ?? undefined,
        tag: data.tag ?? undefined,
        renotify: false,
        vibrate: data.vibrate?.length ? data.vibrate : undefined,
        data: { id: data.id ?? null, url: local(data.url) ?? '/notifications' },
        actions: data.actions ?? [],
    });
}

self.addEventListener('push', (event) => {
    let data;
    try {
        data = event.data.json();
    } catch {
        return;
    }
    event.waitUntil(arrived(data));
});

async function show(path) {
    const open = await windows();
    const client =
        open.find((found) => found.focused) ?? open.find((found) => found.visibilityState === 'visible') ?? open[0];
    if (client) {
        try {
            await client.focus();
            await client.navigate(path);
            return;
        } catch {
            // A window this worker does not control cannot be sent anywhere.
        }
    }
    await self.clients.openWindow(path);
}

self.addEventListener('notificationclick', (event) => {
    const { id, url } = event.notification.data ?? {};
    event.notification.close();
    if (event.action === 'read' && Number.isInteger(id)) {
        event.waitUntil(change('PUT', `/notifications/${id}/read`));
    } else if (event.action === 'snooze' && Number.isInteger(id)) {
        event.waitUntil(change('PUT', `/notifications/${id}/snooze`, { minutes: SNOOZE_MINUTES }));
    } else {
        event.waitUntil(show(local(url) ?? '/notifications'));
    }
});

/** The page names what has been read; its alerts are closed. */
self.addEventListener('message', (event) => {
    const { type, ids, all } = event.data ?? {};
    if (type !== 'close') return;
    event.waitUntil(
        self.registration
            .getNotifications()
            .then((shown) =>
                shown.filter((note) => all || (ids ?? []).includes(note.data?.id)).forEach((note) => note.close()),
            ),
    );
});

/** The browser renewed the subscription: the server is told the new address. */
async function renewed(event) {
    const old = event.oldSubscription;
    if (!old) return;
    const next = event.newSubscription ?? (await self.registration.pushManager.subscribe(old.options));
    const { endpoint, keys } = next.toJSON();
    await change('POST', '/notifications/push/rotate', {
        old_endpoint: old.endpoint,
        endpoint,
        p256dh: keys.p256dh,
        auth: keys.auth,
    });
}

self.addEventListener('pushsubscriptionchange', (event) => event.waitUntil(renewed(event)));
