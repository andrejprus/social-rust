import { Link, router, useForm } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Checkbox, Switch } from '../../components/Choice';
import { CopyLink } from '../../components/CopyLink';
import { DatePicker } from '../../components/DatePicker';
import { Dialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { profileParts } from '../../components/profileParts';
import { Avatar, Button, buttonClass, Field, TextArea } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { addDays } from '../../lib/date';
import { useT, type Key } from '../../lib/i18n';
import type { ProfilePart } from '../../types';
import type { FriendRow } from './Index';
import { inFriends } from '../../layouts/frames';

interface Friend {
    row: FriendRow;
    mutual: number;
    kept: {
        alias: string | null;
        note: string | null;
        pinned: boolean;
        postsMuted: boolean;
        remindOn: string | null;
        hideAnniversary: boolean;
    };
    shareable: boolean;
    removal: {
        lose: ProfilePart[];
        theyLose: ProfilePart[];
        circles: string[];
        follow: 'none' | 'can_keep' | 'ends';
        loseLists: ('friend_list' | 'follow_list')[];
        theyLoseLists: ('friend_list' | 'follow_list')[];
    };
}

export default function FriendShow({ friend, today }: { friend: Friend; today: string }) {
    const t = useT();
    const id = useId();
    const action = useAction();
    const [removing, setRemoving] = useState(false);
    const [keepFollow, setKeepFollow] = useState(true);
    const { row, kept, removal } = friend;
    const person = row.person;
    const parts = (list: ProfilePart[]) => list.map((part) => t(profileParts[part].label)).join(', ');
    const lists = (list: Friend['removal']['loseLists']) =>
        list.map((key) => t(`friends.list_${key}` as Key)).join(', ');
    const consequences: [IconName, string][] = [
        ['unfriend', t('friends.remove_both')],
        ...(removal.lose.length > 0
            ? [['hide', t('friends.remove_you_lose', { parts: parts(removal.lose) })] as [IconName, string]]
            : []),
        ...(removal.theyLose.length > 0
            ? [['lock', t('friends.remove_they_lose', { parts: parts(removal.theyLose) })] as [IconName, string]]
            : []),
        ...(removal.loseLists.length > 0
            ? [['hide', t('friends.remove_you_lose', { parts: lists(removal.loseLists) })] as [IconName, string]]
            : []),
        ...(removal.theyLoseLists.length > 0
            ? [['lock', t('friends.remove_they_lose', { parts: lists(removal.theyLoseLists) })] as [IconName, string]]
            : []),
        ...(removal.circles.length > 0
            ? [['circles', t('friends.remove_circles', { circles: removal.circles.join(', ') })] as [IconName, string]]
            : []),
        ...(removal.follow === 'ends' ? [['rss', t('friends.remove_follow_ends')] as [IconName, string]] : []),
        ['pin', t('friends.remove_private')],
        ['about', t('friends.remove_silent')],
    ];

    return (
        <>
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="friends" />
                    {t('friends.heading')}
                </h2>
                <div className="flex flex-wrap items-center gap-3">
                    <Avatar user={person} className="avatar-large" />
                    <div className="min-w-0 flex-1">
                        <p className="font-semibold break-words">{person.name}</p>
                        <p className="muted break-all">@{person.handle}</p>
                    </div>
                </div>
                <p className="muted">
                    <When text="friends.since" at={row.since} />
                </p>
                <p className="muted">{t(`friends.source_${row.source}` as Key)}</p>
                {row.anniversary !== null && (
                    <p className="label-icon">
                        <AppIcon name="birthday" />
                        {t('friends.anniversary', { years: row.anniversary })}
                    </p>
                )}
                {friend.mutual > 0 && <p className="muted">{t('friends.mutual', { count: friend.mutual })}</p>}
                <Link href={`/u/${person.handle}`} className={buttonClass('secondary')}>
                    <AppIcon name="user" />
                    {t('friends.open_profile')}
                </Link>
                {friend.shareable ? (
                    <CopyLink path={`/u/${person.handle}`} />
                ) : (
                    <p className="muted">{t('friends.not_shareable')}</p>
                )}
            </section>

            <Preferences id={person.id} kept={kept} today={today} />

            <section className="card-body form-stack" aria-labelledby={`${id}-remove`}>
                <h2 id={`${id}-remove`} className="title-card label-icon">
                    <AppIcon name="unfriend" />
                    {t('friends.remove_title')}
                </h2>
                <p className="muted">{t('friends.remove_intro')}</p>
                <Button type="button" variant="danger" icon="unfriend" onClick={() => setRemoving(true)}>
                    {t('friends.remove')}
                </Button>
            </section>

            <Dialog
                open={removing}
                title={t('friends.remove_question', { name: person.name })}
                icon="unfriend"
                onClose={() => setRemoving(false)}
            >
                <div className="form-stack">
                    <ul className="rows">
                        {consequences.map(([icon, text]) => (
                            <li key={`${icon}-${text}`} className="row">
                                <AppIcon name={icon} />
                                <span className="min-w-0 flex-1">{text}</span>
                            </li>
                        ))}
                    </ul>
                    {removal.follow === 'can_keep' && (
                        <Checkbox
                            label={t('friends.keep_follow')}
                            icon="rss"
                            checked={keepFollow}
                            onChange={(event) => setKeepFollow(event.target.checked)}
                        />
                    )}
                    <div className="flex flex-wrap justify-end gap-2">
                        <Button
                            type="button"
                            variant="secondary"
                            icon="clear"
                            data-initial-focus
                            onClick={() => setRemoving(false)}
                        >
                            {t('common.cancel')}
                        </Button>
                        <Button
                            type="button"
                            variant="danger"
                            icon="unfriend"
                            busy={action.running === 'remove'}
                            onClick={() =>
                                router.delete(
                                    `/friends/${person.id}`,
                                    action.track('remove', { data: { keep_follow: keepFollow } }),
                                )
                            }
                        >
                            {t('friends.remove')}
                        </Button>
                    </div>
                </div>
            </Dialog>
        </>
    );
}

function Preferences({ id, kept, today }: { id: number; kept: Friend['kept']; today: string }) {
    const t = useT();
    const form = useForm(`friend-notes:${id}`, {
        alias: kept.alias ?? '',
        note: kept.note ?? '',
        pinned: kept.pinned,
        posts_muted: kept.postsMuted,
        remind_on: kept.remindOn ?? '',
        hide_anniversary: kept.hideAnniversary,
    });
    // A reminder that is already due keeps its day until it is moved or put away.
    const earliest = kept.remindOn && kept.remindOn < today ? kept.remindOn : today;

    return (
        <FormCard
            title={t('friends.private_title')}
            intro={<p className="muted">{t('friends.private_intro')}</p>}
            onSubmit={() => form.put(`/friends/${id}/preferences`, { preserveScroll: true })}
        >
            <Field
                label={t('friends.alias')}
                name="alias"
                icon="edit"
                autoComplete="off"
                maxLength={100}
                value={form.data.alias}
                onChange={(event) => form.setData('alias', event.target.value)}
                error={form.errors.alias}
            />
            <TextArea
                label={t('friends.note')}
                name="note"
                icon="lock"
                maxLength={1000}
                value={form.data.note}
                onChange={(event) => form.setData('note', event.target.value)}
                error={form.errors.note}
            />
            <DatePicker
                label={t('friends.remind_on')}
                name="remind_on"
                icon="reminders"
                value={form.data.remind_on}
                min={earliest}
                max={addDays(today, 3650)}
                onChange={(value) => form.setData('remind_on', value)}
                error={form.errors.remind_on}
            />
            <Switch
                label={t('friends.pin')}
                icon="pin"
                name="pinned"
                checked={form.data.pinned}
                onChange={(event) => form.setData('pinned', event.target.checked)}
            />
            <Switch
                label={t('friends.mute')}
                icon="hide"
                name="posts_muted"
                checked={form.data.posts_muted}
                onChange={(event) => form.setData('posts_muted', event.target.checked)}
            />
            <Checkbox
                label={t('friends.hide_anniversary')}
                icon="birthday"
                name="hide_anniversary"
                checked={form.data.hide_anniversary}
                onChange={(event) => form.setData('hide_anniversary', event.target.checked)}
            />
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}

FriendShow.layout = inFriends<{ friend: Friend }>(({ friend }) => friend.kept.alias ?? friend.row.person.name);
