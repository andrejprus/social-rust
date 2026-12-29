import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { useAction } from '../lib/action';
import { useT } from '../lib/i18n';
import type { Relationship } from '../types';
import { AppIcon } from './AppIcon';
import { Dialog } from './Dialog';
import { Form } from './Form';
import { Button, buttonClass, ErrorText, TextArea } from './ui';

/** What a member can do about friendship from somebody's profile, and on what terms. */
export function FriendActions({ id, name, relationship }: { id: number; name: string; relationship: Relationship }) {
    const t = useT();
    const heading = useId();
    const action = useAction();
    const errors = usePage().props.errors;
    const [asking, setAsking] = useState(false);
    const { state, requestId, conditions, mutual } = relationship;
    const options = (key: string) => action.track(key, { preserveScroll: true, preserveState: true });

    return (
        <section className="card-body form-stack" aria-labelledby={heading}>
            <h2 id={heading} className="title-card label-icon">
                <AppIcon name="friends" />
                {t('friends.heading')}
            </h2>
            <p className="muted">
                {state === 'friends'
                    ? t('friends.you_are_friends', { name })
                    : state === 'outgoing'
                      ? t('requests.waiting', { name })
                      : state === 'incoming'
                        ? t('requests.asked_you', { name })
                        : t(`requests.condition_${conditions}`)}
            </p>
            {mutual > 0 && (
                <p className="muted label-icon">
                    <AppIcon name="friends" />
                    {t('friends.mutual', { count: mutual })}
                </p>
            )}
            <ErrorText>{errors.request}</ErrorText>
            <div className="flex flex-wrap gap-2">
                {state === 'none' && (
                    <Button type="button" icon="user-plus" onClick={() => setAsking(true)}>
                        {t('requests.add')}
                    </Button>
                )}
                {state === 'incoming' && (
                    <>
                        <Button
                            type="button"
                            icon="check"
                            busy={action.running === 'accept'}
                            onClick={() =>
                                router.post(`/friends/requests/${requestId}/acceptance`, {}, options('accept'))
                            }
                        >
                            {t('requests.accept')}
                        </Button>
                        <Link href="/friends/requests" className={buttonClass('secondary')}>
                            <AppIcon name="forward" />
                            {t('requests.open')}
                        </Link>
                    </>
                )}
                {state === 'outgoing' && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="clear"
                        busy={action.running === 'cancel'}
                        onClick={() => router.delete(`/friends/requests/${requestId}`, options('cancel'))}
                    >
                        {t('requests.cancel')}
                    </Button>
                )}
                {state === 'friends' && (
                    <Link href={`/friends/${id}`} className={buttonClass('secondary')}>
                        <AppIcon name="friends" />
                        {t('friends.manage')}
                    </Link>
                )}
            </div>
            <Dialog
                open={asking}
                title={t('requests.add_title', { name })}
                icon="user-plus"
                onClose={() => setAsking(false)}
            >
                <SendRequest
                    id={id}
                    conditions={t(`requests.condition_${conditions}`)}
                    onDone={() => setAsking(false)}
                />
            </Dialog>
        </section>
    );
}

function SendRequest({ id, conditions, onDone }: { id: number; conditions: string; onDone: () => void }) {
    const t = useT();
    // The words not sent yet come back with the page.
    const form = useForm(`friend-request:${id}`, { user: id, intro: '' });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <Form
            title={t('requests.send_title')}
            level={3}
            intro={<p className="muted">{conditions}</p>}
            onSubmit={() =>
                form.post('/friends/requests', { preserveScroll: true, preserveState: true, onSuccess: onDone })
            }
        >
            <TextArea
                label={t('requests.intro')}
                name="intro"
                icon="about"
                maxLength={200}
                value={form.data.intro}
                onChange={(event) => form.setData('intro', event.target.value)}
                error={errors.intro}
            />
            <ErrorText>{errors.request}</ErrorText>
            <Button icon="send" busy={form.processing}>
                {t('requests.send')}
            </Button>
        </Form>
    );
}
