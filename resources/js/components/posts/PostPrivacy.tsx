import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { useT } from '../../lib/i18n';
import { useAction } from '../../lib/action';
import { Checkbox, Switch } from '../Choice';
import { ConfirmDialog } from '../Dialog';
import { DatePicker } from '../DatePicker';
import { FormCard } from '../Form';
import { Pending } from '../Loading';
import { Select } from '../Select';
import { Button } from '../ui';
import { postAudienceIcons, type PostAudience } from './types';

export interface PostDefaults {
    view: PostAudience;
    comment: PostAudience;
    shareable: boolean;
}

export interface BulkChange {
    audience: PostAudience;
    status: 'queued' | 'running' | 'done' | 'failed';
    matched: number;
    changed: number;
    at: string;
}

const offered: PostAudience[] = ['everyone', 'members', 'friends', 'close', 'only_me'];

/** Who reads the next posts. Posts already there keep their own audience. */
export function NewPosts({ defaults }: { defaults: PostDefaults }) {
    const t = useT();
    const action = useAction<'save'>();
    const errors = usePage().props.errors;
    const [form, setForm] = useState(defaults);
    const [widening, setWidening] = useState<string | null>(null);
    const save = (confirmed: boolean) =>
        router.put(
            '/settings/privacy/defaults',
            { ...form, confirm_widening: confirmed },
            action.track('save', {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setWidening(null),
                onError: (failed) => setWidening(failed.confirm_widening ?? null),
            }),
        );
    const options = offered.map((audience) => ({
        value: audience,
        label: t(`post_audience.${audience}`),
        icon: postAudienceIcons[audience],
    }));

    return (
        <>
            <FormCard
                title={t('privacy.defaults_title')}
                icon="posts"
                intro={<p className="muted">{t('privacy.defaults_text')}</p>}
                onSubmit={() => save(false)}
            >
                <Select
                    label={t('posts.who_reads')}
                    icon={postAudienceIcons[form.view] ?? 'lock'}
                    value={form.view}
                    options={options}
                    onChange={(view) => setForm({ ...form, view: view as PostAudience })}
                    error={errors.view}
                />
                <Select
                    label={t('posts.who_comments')}
                    icon={postAudienceIcons[form.comment] ?? 'lock'}
                    value={form.comment}
                    options={options}
                    onChange={(comment) => setForm({ ...form, comment: comment as PostAudience })}
                />
                <Switch
                    label={t('privacy.defaults_shareable')}
                    checked={form.shareable}
                    onChange={(event) => setForm({ ...form, shareable: event.target.checked })}
                />
                <Button icon="save" busy={action.running === 'save'}>
                    {t('common.save')}
                </Button>
            </FormCard>
            <ConfirmDialog
                open={widening !== null}
                title={t('posts.widen_title')}
                text={widening ?? ''}
                confirmLabel={t('posts.widen_confirm')}
                icon="check"
                variant="primary"
                busy={action.running === 'save'}
                onConfirm={() => save(true)}
                onClose={() => setWidening(null)}
            />
        </>
    );
}

/** Narrows many older posts at once, after saying how many. */
export function OlderPosts({ last }: { last: BulkChange | null }) {
    const t = useT();
    const form = useForm({ before: '', audience: 'friends', zone: '', confirmed: false });
    const [found, setFound] = useState<{ asked: string; matched: number; willChange: number } | 'failed' | null>(null);
    const [attempt, setAttempt] = useState(0);
    const { before, audience } = form.data;
    const zone = () => Intl.DateTimeFormat().resolvedOptions().timeZone;
    const asked = before ? `${before} ${audience}` : '';

    useEffect(() => {
        if (!before) return;
        const abort = new AbortController();
        setFound(null);
        const query = new URLSearchParams({ before, audience, zone: zone() });
        fetch(`/settings/privacy/bulk?${query}`, { headers: { Accept: 'application/json' }, signal: abort.signal })
            .then((response) => (response.ok ? response.json() : Promise.reject(response)))
            .then((body: { matched: number; willChange: number }) =>
                setFound({ asked: `${before} ${audience}`, ...body }),
            )
            .catch(() => {
                if (!abort.signal.aborted) setFound('failed');
            });

        return () => abort.abort();
    }, [before, audience, attempt]);

    const answer = found !== null && found !== 'failed' && found.asked === asked ? found : null;

    return (
        <FormCard
            title={t('privacy.bulk_title')}
            icon="history"
            intro={<p className="muted">{t('privacy.bulk_text')}</p>}
            onSubmit={() => {
                form.transform((data) => ({ ...data, zone: zone() }));
                form.post('/settings/privacy/bulk', { preserveScroll: true, onSuccess: () => form.reset() });
            }}
            after={
                last && (
                    <p className="muted" role="status">
                        {t(`privacy.bulk_${last.status}`, { changed: last.changed, matched: last.matched })}
                    </p>
                )
            }
        >
            <DatePicker
                label={t('privacy.bulk_before')}
                name="before"
                icon="calendar"
                value={before}
                onChange={(value) => form.setData('before', value)}
                error={form.errors.before}
            />
            <Select
                label={t('privacy.bulk_target')}
                icon={postAudienceIcons[audience as PostAudience]}
                value={audience}
                options={(['friends', 'only_me'] as const).map((value) => ({
                    value,
                    label: t(`post_audience.${value}`),
                    icon: postAudienceIcons[value],
                }))}
                onChange={(value) => form.setData('audience', value)}
                error={form.errors.audience}
            />
            {before && (
                <div className="reach-line">
                    <Pending
                        busy={found !== 'failed' && answer === null}
                        label={t('privacy.bulk_counting')}
                        error={found === 'failed' ? t('privacy.bulk_count_failed') : undefined}
                        onRetry={() => setAttempt((tries) => tries + 1)}
                    >
                        {answer && (
                            <p role="status">
                                {t('privacy.bulk_found', { matched: answer.matched, change: answer.willChange })}
                            </p>
                        )}
                    </Pending>
                </div>
            )}
            <Checkbox
                label={t('privacy.bulk_confirm')}
                checked={form.data.confirmed}
                onChange={(event) => form.setData('confirmed', event.target.checked)}
                error={form.errors.confirmed}
            />
            <Button icon="lock" busy={form.processing}>
                {t('privacy.bulk_submit')}
            </Button>
        </FormCard>
    );
}
