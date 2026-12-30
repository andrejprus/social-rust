import { useState } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { AppIcon } from '../AppIcon';
import { Form } from '../Form';
import { Skeleton } from '../Loading';
import { ErrorState } from '../States';
import { Button, Field } from '../ui';
import { valueName, type Named } from './sets';

interface Tested {
    id: string;
    author: string;
    excerpt: string;
    sources: [Named, boolean][];
    criteria: [Named, boolean][];
    window: boolean;
    muted: boolean;
    ruledOut: boolean;
    included: boolean;
}

type State =
    | { state: 'loading' | 'failed' }
    | { state: 'refused'; why: string }
    | { state: 'done'; found: Tested }
    | null;

/** Tries the set on one post and says what it meets. Nothing is saved. */
export function SetTest({ set }: { set: number }) {
    const t = useT();
    const [post, setPost] = useState('');
    const [result, setResult] = useState<State>(null);
    const run = () => {
        setResult({ state: 'loading' });
        void sendJson<Tested & { errors?: Record<string, string | string[]> }>('POST', `/feed/sets/${set}/test`, {
            post,
        })
            .then(({ status, data }) => {
                if (status === 200 && data) return setResult({ state: 'done', found: data });
                const why = [data?.errors?.post ?? []].flat()[0];
                setResult(why ? { state: 'refused', why } : { state: 'failed' });
            })
            .catch(() => setResult({ state: 'failed' }));
    };
    const line = (item: Named, met: boolean, key: string) => (
        <li key={key} className="label-icon">
            <AppIcon name={met ? 'done' : 'clear'} />
            {t(met ? 'feedsets.test_met' : 'feedsets.test_missed', {
                name: item.group
                    ? t('feedsets.condition', {
                          field: t(`feedsets.field_${item.kind}` as Key),
                          value: valueName(item, t),
                      })
                    : valueName(item, t),
            })}
        </li>
    );

    return (
        <section className="card-body form-stack">
            <Form title={t('feedsets.test_title')} icon="compare" onSubmit={run}>
                <Field
                    label={t('feedsets.test_post')}
                    name="post"
                    icon="link"
                    autoComplete="off"
                    value={post}
                    onChange={(event) => setPost(event.target.value)}
                    error={result?.state === 'refused' ? result.why : undefined}
                />
                <Button icon="reveal" busy={result?.state === 'loading'}>
                    {t('feedsets.test')}
                </Button>
            </Form>
            {result?.state === 'loading' && <Skeleton shape="list" />}
            {result?.state === 'failed' && <ErrorState text={t('feedsets.test_failed')} onRetry={run} />}
            {result?.state === 'done' && (
                <div className="form-stack" role="status">
                    <p className="font-semibold break-words">{result.found.author}</p>
                    <p className="muted break-words">{result.found.excerpt}</p>
                    <p className={result.found.included ? 'status status-ok' : 'status status-warn'}>
                        <AppIcon name={result.found.included ? 'success' : 'hide'} />
                        {t(result.found.included ? 'feedsets.test_in' : 'feedsets.test_out')}
                    </p>
                    <ul className="form-stack">
                        {result.found.sources.map(([item, met]) => line(item, met, `source-${item.id}`))}
                        {result.found.criteria.map(([item, met]) => line(item, met, `condition-${item.id}`))}
                        {!result.found.window && (
                            <li className="label-icon">
                                <AppIcon name="clock" />
                                {t('feedsets.test_window_out')}
                            </li>
                        )}
                        {result.found.muted && (
                            <li className="label-icon">
                                <AppIcon name="hide" />
                                {t('feedsets.test_muted')}
                            </li>
                        )}
                        {result.found.ruledOut && (
                            <li className="label-icon">
                                <AppIcon name="filter" />
                                {t('feedsets.test_ruled')}
                            </li>
                        )}
                    </ul>
                </div>
            )}
        </section>
    );
}
