import { router, useForm, useRemember } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { FormCard } from '../../components/Form';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useQuietPoll } from '../../lib/poll';
import { inSettings } from '../../layouts/frames';
import { useHydrated } from '../../lib/hydrated';

/** How often the list is read again while the screen is looked at. */
const EVERY_MS = 30_000;

export interface SessionView {
    id: string;
    current: boolean;
    browser: string;
    os: string;
    region: string | null;
    address: string;
    issuedAt: string;
    lastActiveAt: string;
    idleEndsAt: string | null;
    endsAt: string;
    remembered: boolean;
    activity: 'recent' | 'quiet' | 'ended';
    endedAt: string | null;
    reason: string | null;
}

const NONE: FilterValues = { activity: '', browser: '', trust: '' };

export function matching(sessions: SessionView[], filters: FilterValues) {
    return sessions.filter(
        (session) =>
            (!filters.activity || session.activity === filters.activity) &&
            (!filters.browser || session.browser === filters.browser) &&
            (!filters.trust || session.remembered === (filters.trust === 'remembered')),
    );
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
    return (
        <div>
            <dt className="muted">{label}</dt>
            <dd className="break-words">{children}</dd>
        </div>
    );
}

function Session({ session, name, action }: { session: SessionView; name: string; action: ReactNode }) {
    const t = useT();

    return (
        <li className="card-body space-y-3">
            <h3 className="label-icon">
                <AppIcon name="devices" />
                {name}
            </h3>
            {session.current && (
                <p className="status status-ok">
                    <AppIcon name="check" size="sm" />
                    {t('session.current')}
                </p>
            )}
            <dl className="grid gap-x-4 gap-y-2 sm:grid-cols-2">
                <Fact label={t('session.region')}>{session.region ?? t('session.region_unknown')}</Fact>
                <Fact label={t('session.address')}>{session.address}</Fact>
                <Fact label={t('session.issued')}>
                    <When text="session.moment" at={session.issuedAt} time />
                </Fact>
                <Fact label={t('session.last_active')}>
                    <When text="session.moment" at={session.lastActiveAt} time />
                </Fact>
                {session.endedAt ? (
                    <>
                        <Fact label={t('session.ended_at')}>
                            <When text="session.moment" at={session.endedAt} time />
                        </Fact>
                        <Fact label={t('session.why')}>{t(`session.reason.${session.reason}` as Key)}</Fact>
                    </>
                ) : (
                    <>
                        <Fact label={t('session.idle_ends')}>
                            {session.idleEndsAt ? (
                                <When text="session.moment" at={session.idleEndsAt} time />
                            ) : (
                                t('session.remembered')
                            )}
                        </Fact>
                        <Fact label={t('session.ends')}>
                            <When text="session.moment" at={session.endsAt} time />
                        </Fact>
                    </>
                )}
            </dl>
            {action}
        </li>
    );
}

export default function Sessions({ sessions }: { sessions: SessionView[] }) {
    const t = useT();
    const hydrated = useHydrated();
    const [filters, setFilters] = useRemember<FilterValues>(NONE, 'sessions-filters');
    const [ending, setEnding] = useState<SessionView | null>(null);
    const { running, track } = useAction<string>();
    const others = useForm({ password: '' });
    useQuietPoll(EVERY_MS, { only: ['sessions'] });

    const name = (session: SessionView) =>
        t('session.on', {
            browser: t(`session.browser.${session.browser}` as Key),
            os: t(`session.os.${session.os}` as Key),
        });
    const choices = (any: Key, icon: IconName, values: [string, Key][]) => [
        { value: '', label: t(any), icon },
        ...values.map(([value, key]) => ({ value, label: t(key), icon })),
    ];
    const fields: FilterField[] = [
        {
            name: 'activity',
            label: t('session.filter.activity'),
            icon: 'clock',
            options: choices('session.activity.all', 'clock', [
                ['recent', 'session.activity.recent'],
                ['quiet', 'session.activity.quiet'],
                ['ended', 'session.activity.ended'],
            ]),
        },
        {
            name: 'browser',
            label: t('session.filter.browser'),
            icon: 'devices',
            options: choices(
                'session.any_browser',
                'devices',
                [...new Set(sessions.map((session) => session.browser))].map((browser) => [
                    browser,
                    `session.browser.${browser}` as Key,
                ]),
            ),
        },
        {
            name: 'trust',
            label: t('session.filter.trust'),
            icon: 'shield',
            options: choices('session.any_trust', 'shield', [
                ['remembered', 'session.remembered'],
                ['not_remembered', 'session.not_remembered'],
            ]),
        },
    ];
    const shown = matching(sessions, filters);

    const action = (session: SessionView) => {
        if (session.endedAt) return null;
        if (session.current) {
            return (
                <Button
                    type="button"
                    variant="secondary"
                    icon="logout"
                    busy={running === session.id}
                    onClick={() => router.post('/logout', {}, track(session.id))}
                >
                    {t('auth.logout')}
                </Button>
            );
        }

        return (
            <Button
                type="button"
                variant="danger"
                icon="logout"
                busy={running === session.id}
                onClick={() => setEnding(session)}
            >
                {t('session.end')}
            </Button>
        );
    };

    return (
        <>
            <section className="space-y-3" aria-labelledby="sessions-title">
                <h2 id="sessions-title" className="title-card">
                    {t('session.list')}
                </h2>
                <p className="muted">{t('session.intro')}</p>
                <FilterPanel
                    fields={fields}
                    value={filters}
                    total={sessions.length}
                    count={(values) => matching(sessions, values).length}
                    onApply={setFilters}
                />
                {shown.length === 0 ? (
                    <p className="muted" role="status">
                        {t('session.empty')}
                    </p>
                ) : (
                    <ul className="space-y-3">
                        {shown.map((session) => (
                            <Session key={session.id} session={session} name={name(session)} action={action(session)} />
                        ))}
                    </ul>
                )}
            </section>

            <FormCard
                title={t('settings.other_sessions')}
                action="/settings/sessions"
                intro={<p className="muted">{t('settings.other_sessions_text')}</p>}
                onSubmit={() => {
                    others.delete('/settings/sessions', {
                        preserveScroll: true,
                        onFinish: () => clearSecrets(others, 'password'),
                    });
                }}
            >
                <PasswordField
                    label={t('field.password')}
                    name="sessions_password"
                    autoComplete="current-password"
                    required
                    value={others.data.password}
                    onChange={(value) => {
                        others.setData('password', value);
                        others.clearErrors('password');
                    }}
                    error={others.errors.password}
                />
                <Button icon="logout" variant="secondary" busy={others.processing} disabled={!hydrated}>
                    {t('settings.log_out_others')}
                </Button>
            </FormCard>

            <ConfirmDialog
                open={ending !== null}
                title={t('session.end_title')}
                text={ending ? t('session.end_text', { name: name(ending) }) : ''}
                confirmLabel={t('session.end')}
                icon="logout"
                onClose={() => setEnding(null)}
                onConfirm={() => {
                    const session = ending!;
                    setEnding(null);
                    router.delete(`/settings/sessions/${session.id}`, track(session.id, { preserveScroll: true }));
                }}
            />
        </>
    );
}

Sessions.layout = inSettings((_, t) => t('settings.sessions'));
