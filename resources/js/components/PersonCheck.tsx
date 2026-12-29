import { useEffect, useRef, useState } from 'react';

import { useT, type Key } from '../lib/i18n';
import type { ProfilePart } from '../types';
import { AppIcon } from './AppIcon';
import { FormCard } from './Form';
import { Pending } from './Loading';
import { profileParts } from './profileParts';
import { Button, Field } from './ui';

interface Explanation {
    handle: string;
    /** Absent when that person's card is not shown to the owner. */
    name: string | null;
    parts: { part: ProfilePart; allowed: boolean; reason: string }[];
}

/** "What can this person see?": each part of the profile with the reason, for the owner only. */
export function PersonCheck() {
    const t = useT();
    const [handle, setHandle] = useState('');
    const [busy, setBusy] = useState(false);
    const [answer, setAnswer] = useState<{ person: Explanation | null } | 'failed' | 'empty' | null>(null);

    const running = useRef<AbortController | null>(null);

    useEffect(() => () => running.current?.abort(), []);

    // A reply for a handle that has been edited since is dropped.
    const stop = () => {
        running.current?.abort();
        setBusy(false);
    };
    const ask = () => {
        stop();
        if (handle.trim() === '') return setAnswer('empty');

        const abort = new AbortController();
        running.current = abort;
        setBusy(true);
        setAnswer(null);
        fetch(`/settings/privacy/check?${new URLSearchParams({ handle })}`, {
            headers: { Accept: 'application/json' },
            signal: abort.signal,
        })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then((body: { person: Explanation | null }) => {
                if (!abort.signal.aborted) setAnswer(body);
            })
            .catch(() => {
                if (!abort.signal.aborted) setAnswer('failed');
            })
            .finally(() => {
                if (!abort.signal.aborted) setBusy(false);
            });
    };
    const person = typeof answer === 'object' ? answer?.person : undefined;

    return (
        <FormCard
            title={t('privacy.check_title')}
            intro={<p className="muted">{t('privacy.check_intro')}</p>}
            onSubmit={ask}
            after={
                <Pending
                    busy={busy}
                    label={t('privacy.checking')}
                    error={answer === 'failed' ? t('privacy.check_failed') : undefined}
                    onRetry={ask}
                >
                    <div role="status">
                        {person === null && <p className="muted">{t('privacy.unknown_handle')}</p>}
                        {person && (
                            <>
                                <p className="font-semibold break-words">
                                    {person.name ? `${person.name} (@${person.handle})` : `@${person.handle}`}
                                </p>
                                <ul className="rows">
                                    {person.parts.map((item) => (
                                        <li key={item.part} className="row">
                                            <AppIcon name={profileParts[item.part].icon} />
                                            <div className="min-w-0 flex-1">
                                                <p className="font-semibold">{t(profileParts[item.part].label)}</p>
                                                <p className="muted">{t(`privacy_reason.${item.reason}` as Key)}</p>
                                            </div>
                                            <p className="label-icon">
                                                <AppIcon name={item.allowed ? 'done' : 'forbidden'} />
                                                {t(item.allowed ? 'privacy.sees' : 'privacy.sees_not')}
                                            </p>
                                        </li>
                                    ))}
                                </ul>
                            </>
                        )}
                    </div>
                </Pending>
            }
        >
            <Field
                label={t('privacy.check_handle')}
                name="check"
                icon="at"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                maxLength={100}
                value={handle}
                onChange={(event) => {
                    stop();
                    setHandle(event.target.value);
                    setAnswer(null);
                }}
                error={answer === 'empty' ? t('validation_rule.required_field') : undefined}
            />
            <Button icon="search" busy={busy}>
                {t('privacy.check_submit')}
            </Button>
        </FormCard>
    );
}
