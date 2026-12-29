import { router, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ListAudienceFields, type ListRule } from '../../components/ListAudienceFields';
import { RadioGroup, Switch } from '../../components/Choice';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { PersonRow } from '../../components/PersonRow';
import { Button } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { CircleSummary, FollowPolicy, PersonSummary, WhoCanRequest } from '../../types';
import { inSettings } from '../../layouts/frames';

export default function FriendSettings({
    settings,
    friendList,
    mutualOnly,
    followList,
    circles,
    refused,
}: {
    settings: {
        whoCanRequest: WhoCanRequest;
        requestsPaused: boolean;
        contactSharing: boolean;
        followPolicy: FollowPolicy;
        friendsMayFollow: boolean;
        followInvites: boolean;
    };
    friendList: ListRule;
    mutualOnly: boolean;
    followList: ListRule;
    circles: CircleSummary[];
    refused: PersonSummary[];
}) {
    const t = useT();
    const id = useId();
    const action = useAction<number>();
    const form = useForm({
        who_can_request: settings.whoCanRequest,
        requests_paused: settings.requestsPaused,
        contact_sharing: settings.contactSharing,
        friend_list_audience: friendList.audience,
        friend_list_circles: friendList.circles,
        friend_list_mutual_only: mutualOnly,
        follow_policy: settings.followPolicy,
        friends_may_follow: settings.friendsMayFollow,
        follow_invites: settings.followInvites,
        follow_list_audience: followList.audience,
        follow_list_circles: followList.circles,
        confirm_widening: false,
    });
    const save = (confirmed: boolean) => {
        form.transform((data) => ({ ...data, confirm_widening: confirmed }));
        form.put('/settings/friends', { preserveScroll: true });
    };

    return (
        <>
            <FormCard
                title={t('friends.settings_title')}
                intro={<p className="muted">{t('friends.settings_intro')}</p>}
                onSubmit={() => save(false)}
                after={
                    <ConfirmDialog
                        open={Boolean(form.errors.confirm_widening)}
                        title={t('privacy.widening_title')}
                        text={form.errors.confirm_widening ?? ''}
                        confirmLabel={t('privacy.widening_confirm')}
                        icon="everyone"
                        variant="primary"
                        busy={form.processing}
                        onClose={() => form.clearErrors('confirm_widening')}
                        onConfirm={() => save(true)}
                    />
                }
            >
                <RadioGroup
                    label={t('friends.who_can_request')}
                    name="who_can_request"
                    value={form.data.who_can_request}
                    options={[
                        { value: 'members', label: t('friends.who_members'), icon: 'groups' },
                        { value: 'friends_of_friends', label: t('friends.who_mutual'), icon: 'friends' },
                        { value: 'nobody', label: t('friends.who_nobody'), icon: 'lock' },
                    ]}
                    onChange={(who) => form.setData('who_can_request', who as WhoCanRequest)}
                    error={form.errors.who_can_request}
                />
                <Switch
                    label={t('friends.pause_requests')}
                    icon="forbidden"
                    name="requests_paused"
                    checked={form.data.requests_paused}
                    onChange={(event) => form.setData('requests_paused', event.target.checked)}
                />
                <ListAudienceFields
                    label={t('friends.list_audience')}
                    name="friend_list"
                    audience={form.data.friend_list_audience}
                    chosen={form.data.friend_list_circles}
                    circles={circles}
                    onAudience={(audience) => form.setData('friend_list_audience', audience)}
                    onCircles={(ids) => form.setData('friend_list_circles', ids)}
                    error={form.errors.friend_list_audience}
                />
                <Switch
                    label={t('friends.list_mutual_only')}
                    icon="friends"
                    name="friend_list_mutual_only"
                    checked={form.data.friend_list_mutual_only}
                    onChange={(event) => form.setData('friend_list_mutual_only', event.target.checked)}
                />
                <Switch
                    label={t('friends.contact_sharing')}
                    icon="copy"
                    name="contact_sharing"
                    checked={form.data.contact_sharing}
                    onChange={(event) => form.setData('contact_sharing', event.target.checked)}
                />
                <RadioGroup
                    label={t('follow.policy')}
                    name="follow_policy"
                    value={form.data.follow_policy}
                    options={[
                        { value: 'open', label: t('follow.policy_open'), icon: 'groups' },
                        { value: 'approval', label: t('follow.policy_approval'), icon: 'check' },
                        { value: 'nobody', label: t('follow.policy_nobody'), icon: 'lock' },
                    ]}
                    onChange={(policy) => form.setData('follow_policy', policy as FollowPolicy)}
                    error={form.errors.follow_policy}
                />
                <Switch
                    label={t('follow.friends_may_follow')}
                    icon="friends"
                    name="friends_may_follow"
                    checked={form.data.friends_may_follow}
                    onChange={(event) => form.setData('friends_may_follow', event.target.checked)}
                />
                <ListAudienceFields
                    label={t('follow.list_audience')}
                    name="follow_list"
                    audience={form.data.follow_list_audience}
                    chosen={form.data.follow_list_circles}
                    circles={circles}
                    onAudience={(audience) => form.setData('follow_list_audience', audience)}
                    onCircles={(ids) => form.setData('follow_list_circles', ids)}
                    error={form.errors.follow_list_audience}
                />
                <Switch
                    label={t('follow.invites')}
                    icon="send"
                    name="follow_invites"
                    checked={form.data.follow_invites}
                    onChange={(event) => form.setData('follow_invites', event.target.checked)}
                />
                <p className="muted">{t('follow.invites_hint')}</p>
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="forbidden" />
                    {t('friends.refused_title')}
                </h2>
                <p className="muted">{t('friends.refused_text')}</p>
                {refused.length === 0 ? (
                    <p className="muted">{t('friends.refused_empty')}</p>
                ) : (
                    <ul className="rows">
                        {refused.map((person) => (
                            <PersonRow
                                key={person.id}
                                person={person}
                                actions={
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="check"
                                        busy={action.running === person.id}
                                        aria-label={t('friends.allow_again_label', { name: person.name })}
                                        onClick={() =>
                                            router.delete(
                                                `/settings/friends/refusals/${person.id}`,
                                                action.track(person.id, { preserveScroll: true }),
                                            )
                                        }
                                    >
                                        {t('friends.allow_again')}
                                    </Button>
                                }
                            />
                        ))}
                    </ul>
                )}
            </section>
        </>
    );
}

FriendSettings.layout = inSettings((_, t) => t('settings.friends'));
