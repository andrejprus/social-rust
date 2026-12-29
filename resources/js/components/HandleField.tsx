import { useEffect, useState } from 'react';

import { useT } from '../lib/i18n';
import { Pending } from './Loading';
import { Field } from './ui';

const pause = 500;

interface Answer {
    available: boolean;
    message: string;
    url: string | null;
}

/** A handle input that asks whether the handle may be taken once typing pauses. */
export function HandleField({
    value,
    onChange,
    error,
    label,
    required,
}: {
    value: string;
    onChange: (value: string) => void;
    error?: string;
    label?: string;
    required?: boolean;
}) {
    const t = useT();
    const [answer, setAnswer] = useState<(Answer & { asked: string }) | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);
    const [asking, setAsking] = useState(false);

    useEffect(() => {
        setAnswer(null);
        setAsking(false);
        if (value.trim() === '') return;

        const abort = new AbortController();
        const timer = setTimeout(() => {
            setAsking(true);
            fetch(`/settings/handle/availability?${new URLSearchParams({ handle: value })}`, {
                headers: { Accept: 'application/json' },
                signal: abort.signal,
            })
                .then((response) => (response.ok ? response.json() : Promise.reject(response)))
                .then((body: Answer) => setAnswer({ ...body, asked: value }))
                .catch(() => {
                    if (!abort.signal.aborted) setAnswer('failed');
                })
                .finally(() => {
                    if (!abort.signal.aborted) setAsking(false);
                });
        }, pause);

        return () => {
            clearTimeout(timer);
            abort.abort();
        };
    }, [value, attempt]);

    return (
        <div>
            <Field
                label={label ?? t('field.handle')}
                icon="at"
                aria-required={required}
                name="handle"
                autoComplete="nickname"
                autoCapitalize="none"
                spellCheck={false}
                maxLength={30}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                error={error}
            />
            <Pending
                busy={asking}
                label={t('handle.checking')}
                error={answer === 'failed' ? t('handle.check_failed') : undefined}
                onRetry={() => setAttempt(attempt + 1)}
            >
                <p role="status" className="muted break-all">
                    {answer !== null && answer !== 'failed' && answer.asked === value && (
                        <>
                            {answer.message} {answer.url}
                        </>
                    )}
                </p>
            </Pending>
        </div>
    );
}
