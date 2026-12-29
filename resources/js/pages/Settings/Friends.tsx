import { router, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { audienceIcons } from '../../components/AudienceSelect';
import { RadioGroup, Switch } from '../../components/Choice';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { PersonRow } from '../../components/PersonRow';
import { Select } from '../../components/Select';
import { Button } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { Audience, PersonSummary, WhoCanRequest } from '../../types';

export default function FriendSettings({
    settings,
    friendList,
    refused,
}: {
    settings: { whoCanRequest: WhoCanRequest; requestsPaused: boolean; contactSharing: boolean };
    friendList: { audience: Audience; mutualOnly: boolean };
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
        friend_list_mutual_only: friendList.mutualOnly,
        confirm_widening: false,
    });
    const save = (confirmed: boolean) => {
        form.transform((data) => ({ ...data, confirm_widening: confirmed }));
        form.put('/settings/friends', { preserveScroll: true });
    };

    return (
        <SettingsLayout title={t('settings.friends')}>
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
                <Select
                    label={t('friends.list_audience')}
                    name="friend_list_audience"
                    icon={audienceIcons[form.data.friend_list_audience]}
                    value={form.data.friend_list_audience}
                    options={(['members', 'friends', 'only_me'] as const).map((audience) => ({
                        value: audience,
                        label: t(`audience.${audience}`),
                        icon: audienceIcons[audience],
                    }))}
                    onChange={(audience) => form.setData('friend_list_audience', audience as Audience)}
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
        </SettingsLayout>
    );
}
