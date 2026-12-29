import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { ConfirmDialog, Dialog } from '../Dialog';
import { Form } from '../Form';
import { Select } from '../Select';
import { Button, buttonClass, ErrorText } from '../ui';
import type { PostStage } from './types';

export interface Pin {
    id: string;
    excerpt: string;
    until: string | null;
}

const durations = ['0', '1', '7', '30'] as const;

/** What an author can do with a post that is out: correct, pin, put away and delete. */
export function PostLifeActions({
    post,
    stage,
    pinned,
    pins,
    maxPins,
    historyShown,
}: {
    post: string;
    stage: PostStage;
    pinned: boolean;
    pins: Pin[];
    maxPins: number;
    /** There is a history worth opening. */
    historyShown: boolean;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'pin' | 'archive' | 'delete'>();
    const [asking, setAsking] = useState<'pin' | 'delete' | 'archive' | null>(null);
    const [days, setDays] = useState<string>('0');
    const full = !pinned && pins.length >= maxPins;
    const [replace, setReplace] = useState('');
    // Those who could read it are not the same as when it was put away.
    const widens = errors.confirm_widening;

    const unarchive = (confirmed: boolean) =>
        router.delete(
            `/posts/${post}/archive`,
            action.track('archive', { data: { confirm_widening: confirmed }, preserveScroll: true }),
        );

    return (
        <div className="form-stack">
            <div className="flex flex-wrap gap-2">
                {stage === 'published' && (
                    <>
                        <Link href={`/posts/${post}/edit`} className={buttonClass()}>
                            <AppIcon name="edit" />
                            {t('posts.correct')}
                        </Link>
                        <Button type="button" variant="secondary" icon="pin" onClick={() => setAsking('pin')}>
                            {t(pinned ? 'posts.pin_change' : 'posts.pin')}
                        </Button>
                        {pinned && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="unpin"
                                busy={action.running === 'pin'}
                                onClick={() =>
                                    router.delete(`/posts/${post}/pin`, action.track('pin', { preserveScroll: true }))
                                }
                            >
                                {t('posts.unpin')}
                            </Button>
                        )}
                        <Button type="button" variant="secondary" icon="saved" onClick={() => setAsking('archive')}>
                            {t('posts.to_archive')}
                        </Button>
                    </>
                )}
                {stage === 'archived' && (
                    <Button
                        type="button"
                        icon="undo"
                        busy={action.running === 'archive'}
                        onClick={() => unarchive(false)}
                    >
                        {t('posts.from_archive')}
                    </Button>
                )}
                {historyShown && (
                    <Link href={`/posts/${post}/history`} className={buttonClass('secondary')}>
                        <AppIcon name="history" />
                        {t('posts.history')}
                    </Link>
                )}
                {(stage === 'published' || stage === 'archived') && (
                    <Button type="button" variant="secondary" icon="delete" onClick={() => setAsking('delete')}>
                        {t('posts.delete_post')}
                    </Button>
                )}
            </div>

            <Dialog open={asking === 'pin'} title={t('posts.pin_title')} icon="pin" onClose={() => setAsking(null)}>
                <Form
                    title={t('posts.pin_form')}
                    level={3}
                    onSubmit={() =>
                        router.put(
                            `/posts/${post}/pin`,
                            { days: Number(days), replace: full ? replace : null },
                            action.track('pin', { preserveScroll: true, onSuccess: () => setAsking(null) }),
                        )
                    }
                >
                    <Select
                        label={t('posts.pin_duration')}
                        icon="calendar"
                        value={days}
                        options={durations.map((value) => ({
                            value,
                            label: t(`posts.pin_days_${value}`),
                            icon: 'calendar',
                        }))}
                        onChange={setDays}
                        error={errors.days}
                    />
                    {full && (
                        <Select
                            label={t('posts.pin_replace')}
                            icon="pin"
                            value={replace}
                            options={[
                                { value: '', label: t('posts.pin_choose'), icon: 'unknown' },
                                ...pins.map((pin) => ({
                                    value: pin.id,
                                    label: pin.excerpt || t('posts.no_words'),
                                    icon: 'pin' as const,
                                })),
                            ]}
                            onChange={setReplace}
                        />
                    )}
                    <ErrorText>{errors.replace}</ErrorText>
                    <Button icon="pin" busy={action.running === 'pin'}>
                        {t('posts.pin')}
                    </Button>
                </Form>
            </Dialog>
            <ConfirmDialog
                open={asking === 'archive'}
                title={t('posts.archive_title')}
                text={t('posts.archive_text')}
                confirmLabel={t('posts.to_archive')}
                icon="saved"
                variant="primary"
                busy={action.running === 'archive'}
                onConfirm={() =>
                    router.put(
                        `/posts/${post}/archive`,
                        {},
                        action.track('archive', { preserveScroll: true, onSuccess: () => setAsking(null) }),
                    )
                }
                onClose={() => setAsking(null)}
            />
            <ConfirmDialog
                open={asking === 'delete'}
                title={t('posts.delete_post_title')}
                text={t('posts.delete_post_text')}
                confirmLabel={t('posts.delete_post')}
                icon="delete"
                busy={action.running === 'delete'}
                onConfirm={() =>
                    router.delete(
                        `/posts/${post}`,
                        action.track('delete', { data: { from: null }, onSuccess: () => setAsking(null) }),
                    )
                }
                onClose={() => setAsking(null)}
            />
            <ConfirmDialog
                open={stage === 'archived' && !!widens}
                title={t('posts.widen_title')}
                text={widens ?? ''}
                confirmLabel={t('posts.restore_anyway')}
                icon="undo"
                variant="primary"
                busy={action.running === 'archive'}
                onConfirm={() => unarchive(true)}
                onClose={() => router.reload()}
            />
        </div>
    );
}
