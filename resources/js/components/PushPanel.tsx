import { router, usePage } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';

import { useAction } from '../lib/action';
import { useT, type Key } from '../lib/i18n';
import { browserName, currentSubscription, deviceClass, markOf, pushSupported, subscribeBrowser } from '../lib/push';
import { AppIcon } from './AppIcon';
import { FilterPanel, type FilterField, type FilterValues } from './FilterPanel';
import { Skeleton } from './Loading';
import { Select } from './Select';
import { ErrorState } from './States';
import { Button, ErrorText } from './ui';
import { When } from './When';

export interface Registration {
    id: number;
    browser: string;
    deviceClass: 'desktop' | 'mobile';
    vibration: string;
    current: boolean;
    mark: string;
    createdAt: string;
    lastSuccessAt: string | null;
    expired: boolean;
}

export interface Push {
    offered: boolean;
    publicKey: string;
    registrations: Registration[];
}

/** What this browser says of itself, read after the page is on it. */
type Own =
    | { state: 'checking' }
    | { state: 'unsupported' }
    | { state: 'failed' }
    | { state: 'known'; permission: NotificationPermission; mark: string | null };

const quiet = { preserveScroll: true, preserveState: true, only: ['push', 'status'] };
const VIBRATIONS = ['none', 'short', 'double'];

export function PushPanel({ push }: { push: Push }) {
    const t = useT();
    const action = useAction<string>();
    const errors = usePage().props.errors;
    const [own, setOwn] = useState<Own>({ state: 'checking' });
    const [asking, setAsking] = useState(false);
    const [failed, setFailed] = useState(false);
    const [filters, setFilters] = useState<FilterValues>({ browser: '', state: '', success: '' });
    const dropped = useRef(false);

    const check = useCallback(async () => {
        if (!pushSupported()) {
            setOwn({ state: 'unsupported' });
            return;
        }
        try {
            const subscription = await currentSubscription();
            const mark = subscription ? await markOf(subscription.endpoint) : null;
            setOwn({ state: 'known', permission: Notification.permission, mark });
        } catch {
            setOwn({ state: 'failed' });
        }
    }, []);
    useEffect(() => void check(), [check]);

    // A permission or subscription taken back in the browser ends its registration here too.
    const stale =
        own.state === 'known' && (own.permission !== 'granted' || own.mark === null)
            ? push.registrations.find((row) => row.current)
            : undefined;
    useEffect(() => {
        if (!stale || dropped.current || asking) return;
        dropped.current = true;
        router.delete(`/notifications/push/${stale.id}`, { ...quiet, async: true });
    }, [stale, asking]);

    const enable = async () => {
        setAsking(true);
        setFailed(false);
        try {
            const permission = await Notification.requestPermission();
            if (permission !== 'granted') {
                await check();
                setAsking(false);
                return;
            }
            const dead = push.registrations.some(
                (row) => row.expired && own.state === 'known' && row.mark === own.mark,
            );
            const subscription = await subscribeBrowser(push.publicKey, dead);
            const { endpoint, keys } = subscription.toJSON();
            router.post(
                '/notifications/push',
                {
                    endpoint: endpoint ?? '',
                    p256dh: keys?.p256dh ?? '',
                    auth: keys?.auth ?? '',
                    device_class: deviceClass(navigator.userAgent, navigator.maxTouchPoints),
                    browser: browserName(navigator.userAgent),
                },
                {
                    ...quiet,
                    onFinish: () => {
                        dropped.current = false;
                        // Only after the browser is read again, or the new row would look stale.
                        void check().then(() => setAsking(false));
                    },
                },
            );
        } catch {
            setFailed(true);
            setAsking(false);
        }
    };

    const remove = (row: Registration) => {
        router.delete(
            `/notifications/push/${row.id}`,
            action.track(`remove-${row.id}`, {
                ...quiet,
                onSuccess: () => {
                    if (row.current) void currentSubscription().then((held) => held?.unsubscribe().then(check));
                },
            }),
        );
    };

    const listed = own.state === 'known' && push.registrations.some((row) => row.mark === own.mark && !row.expired);
    const name = (row: Registration) =>
        `${t(`push.browser_${row.browser}` as Key)}, ${t(`push.class_${row.deviceClass}`)}`;
    const matches = (values: FilterValues) =>
        push.registrations.filter(
            (row) =>
                (!values.browser || row.browser === values.browser) &&
                (!values.state || row.expired === (values.state === 'expired')) &&
                (!values.success || (row.lastSuccessAt !== null) === (values.success === 'some')),
        );
    const any = { value: '', label: t('notification.filter_any'), icon: 'list-check' as const };
    const fields: FilterField[] = [
        {
            name: 'browser',
            label: t('push.filter_browser'),
            icon: 'devices',
            options: [
                any,
                ...['chrome', 'edge', 'firefox', 'safari', 'other'].map((browser) => ({
                    value: browser,
                    label: t(`push.browser_${browser}` as Key),
                    icon: 'devices' as const,
                })),
            ],
        },
        {
            name: 'state',
            label: t('push.filter_state'),
            icon: 'bell-ringing',
            options: [
                any,
                { value: 'active', label: t('push.state_active'), icon: 'check' },
                { value: 'expired', label: t('push.state_expired'), icon: 'error' },
            ],
        },
        {
            name: 'success',
            label: t('push.filter_success'),
            icon: 'clock',
            options: [
                any,
                { value: 'some', label: t('push.filter_success_some'), icon: 'check' },
                { value: 'never', label: t('push.filter_success_never'), icon: 'clock' },
            ],
        },
    ];
    const shown = matches(filters);

    const invitation = () => {
        if (!push.offered) return <p className="muted">{t('push.unavailable')}</p>;
        if (own.state === 'checking') return <Skeleton shape="codes" />;
        if (own.state === 'failed') return <ErrorState text={t('push.retry_check')} onRetry={() => void check()} />;
        if (own.state === 'unsupported') return <p className="muted">{t('push.unsupported')}</p>;
        if (own.permission === 'denied') {
            return (
                <p role="status" className="muted">
                    {t(`push.denied_${browserName(navigator.userAgent)}`)}
                </p>
            );
        }

        return (
            <>
                <p>{t('push.explain')}</p>
                <p className="muted">{t(`push.permission`, { state: t(`push.permission_${own.permission}`) })}</p>
                {!listed && (
                    <Button type="button" icon="bell-ringing" busy={asking} onClick={() => void enable()}>
                        {t(own.permission === 'granted' ? 'push.reconnect' : 'push.enable')}
                    </Button>
                )}
            </>
        );
    };

    return (
        <section className="card-body form-stack" aria-labelledby="push">
            <h2 id="push" className="title-card">
                {t('push.title')}
            </h2>
            {invitation()}
            {failed && <ErrorText>{t('push.failed')}</ErrorText>}
            <ErrorText>{errors.endpoint ?? errors.vibration}</ErrorText>
            <p className="muted">{t('push.limits')}</p>
            <h3 className="title-card">{t('push.list_title')}</h3>
            {push.registrations.length === 0 ? (
                <p className="muted">{t('push.list_empty')}</p>
            ) : (
                <>
                    <FilterPanel
                        fields={fields}
                        value={filters}
                        count={(values) => matches(values).length}
                        total={push.registrations.length}
                        onApply={setFilters}
                    />
                    {shown.length === 0 && <p className="muted">{t('push.list_none_match')}</p>}
                    <ul className="rows">
                        {shown.map((row) => (
                            <li key={row.id} className="form-stack">
                                <p className="label-icon">
                                    <AppIcon name={row.deviceClass} />
                                    <span className="min-w-0 break-words">
                                        {row.current ? `${name(row)} (${t('push.this_browser')})` : name(row)}
                                    </span>
                                </p>
                                <p className="label-icon">
                                    <AppIcon name={row.expired ? 'error' : 'check'} />
                                    {t(row.expired ? 'push.state_expired' : 'push.state_active')}
                                </p>
                                <p className="muted">
                                    {row.lastSuccessAt ? (
                                        <When text="push.last_success" at={row.lastSuccessAt} time />
                                    ) : (
                                        t('push.never_delivered')
                                    )}
                                </p>
                                <Select
                                    name={`vibration-${row.id}`}
                                    label={t('push.vibration')}
                                    icon="mobile"
                                    options={VIBRATIONS.map((value) => ({
                                        value,
                                        label: t(`push.vibration_${value}` as Key),
                                        icon: 'mobile' as const,
                                    }))}
                                    value={row.vibration}
                                    busy={action.running === `vibration-${row.id}`}
                                    onChange={(vibration) =>
                                        router.put(
                                            `/notifications/push/${row.id}`,
                                            { vibration },
                                            action.track(`vibration-${row.id}`, quiet),
                                        )
                                    }
                                />
                                <div className="flex flex-wrap gap-2">
                                    {push.offered && !row.expired && (
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            icon="bell-ringing"
                                            busy={action.running === `test-${row.id}`}
                                            onClick={() =>
                                                router.post(
                                                    '/notifications/push/test',
                                                    { id: row.id },
                                                    action.track(`test-${row.id}`, quiet),
                                                )
                                            }
                                        >
                                            {t('push.test')}
                                        </Button>
                                    )}
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="delete"
                                        busy={action.running === `remove-${row.id}`}
                                        aria-label={t('push.remove_named', { name: name(row) })}
                                        onClick={() => remove(row)}
                                    >
                                        {t('push.remove')}
                                    </Button>
                                </div>
                            </li>
                        ))}
                    </ul>
                </>
            )}
        </section>
    );
}
