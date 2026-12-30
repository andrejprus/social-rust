import { router, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Button } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { inGuest } from '../../layouts/frames';
import type { SessionView } from '../Settings/Sessions';

/** A sign-in over the limit: one older session has to make room before anything else opens. */
export default function SessionLimit({ sessions }: { sessions: SessionView[] }) {
    const t = useT();
    const { errors } = usePage().props;
    const { running, track } = useAction<string>();

    return (
        <div className="space-y-4">
            <h1 className="title-page">{t('session.limit.title')}</h1>
            <p className="muted">{t('session.limit.text')}</p>
            {errors.session && (
                <p className="status status-danger" role="alert">
                    <AppIcon name="error" size="sm" />
                    {errors.session}
                </p>
            )}
            <ul className="space-y-3">
                {sessions.map((session) => (
                    <li key={session.id} className="space-y-2">
                        <h2 className="label-icon">
                            <AppIcon name="devices" />
                            {t('session.on', {
                                browser: t(`session.browser.${session.browser}` as Key),
                                os: t(`session.os.${session.os}` as Key),
                            })}
                        </h2>
                        <p className="muted break-words">
                            {session.address}
                            {' · '}
                            <When text="session.last_used" at={session.lastActiveAt} time />
                        </p>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="logout"
                            busy={running === session.id}
                            disabled={running !== null}
                            onClick={() =>
                                router.post('/settings/sessions/limit', { session: session.id }, track(session.id))
                            }
                        >
                            {t('session.limit.replace')}
                        </Button>
                    </li>
                ))}
            </ul>
            <Button
                type="button"
                variant="secondary"
                icon="clear"
                busy={running === 'logout'}
                onClick={() => router.post('/logout', {}, track('logout'))}
            >
                {t('auth.logout')}
            </Button>
        </div>
    );
}

SessionLimit.layout = inGuest((_, t) => ({ title: t('session.limit.title'), variant: 'focused' }));
