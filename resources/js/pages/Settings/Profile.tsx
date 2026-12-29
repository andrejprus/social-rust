import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { AudienceSelect, audiences } from '../../components/AudienceSelect';
import { FormCard } from '../../components/Form';
import { ProfileDetails } from '../../components/ProfileDetails';
import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { ConfirmDialog } from '../../components/Dialog';
import { FilePicker } from '../../components/FilePicker';
import { LiveCheck } from '../../components/LiveCheck';
import { ReachLine, useReach } from '../../components/Reach';
import { Avatar, Button, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { Audience, PublicCard } from '../../types';
import { inSettings } from '../../layouts/frames';

interface Editable {
    bio: string | null;
    cardAudience: Audience;
    bioAudience: Audience;
    birthDateAudience: Audience;
    genderAudience: Audience;
}

export default function ProfileSettings({
    profile,
    previews,
}: {
    profile: Editable;
    previews: Record<Audience, PublicCard | null>;
}) {
    const t = useT();
    const user = usePage().props.user!;
    const [removing, setRemoving] = useState(false);
    const action = useAction();
    const photo = useForm<{ avatar: File | null }>({ avatar: null });
    const form = useForm('put', '/settings/profile', {
        birth_date: user.birthDate ?? '',
        gender: user.gender ?? '',
        bio: profile.bio ?? '',
        card_audience: profile.cardAudience,
        bio_audience: profile.bioAudience,
        birth_date_audience: profile.birthDateAudience,
        gender_audience: profile.genderAudience,
        confirm_widening: false,
    });
    const reach = useReach({
        card: form.data.card_audience,
        bio: form.data.bio_audience,
        birth_date: form.data.birth_date_audience,
        gender: form.data.gender_audience,
    });
    // The server refuses to show more to anybody until the owner has agreed to the numbers.
    const save = (confirmed: boolean) => {
        form.transform((data) => ({ ...data, confirm_widening: confirmed }));
        form.put('/settings/profile', { preserveScroll: true });
    };

    return (
        <>
            <FormCard
                title={t('field.avatar')}
                className="flex flex-wrap items-center gap-3"
                after={
                    <>
                        {photo.progress && (
                            <progress
                                className="progress"
                                max={100}
                                value={photo.progress.percentage}
                                aria-label={t('settings.uploading')}
                            />
                        )}
                        <ConfirmDialog
                            open={removing}
                            title={t('confirm.remove_photo_title')}
                            text={t('confirm.remove_photo_text')}
                            confirmLabel={t('settings.remove_photo')}
                            icon="delete"
                            busy={action.running !== null}
                            onClose={() => setRemoving(false)}
                            onConfirm={() =>
                                router.delete(
                                    '/settings/avatar',
                                    action.track('remove', {
                                        preserveScroll: true,
                                        onFinish: () => setRemoving(false),
                                    }),
                                )
                            }
                        />
                    </>
                }
                onSubmit={() => {
                    photo.post('/settings/avatar', { preserveScroll: true, onSuccess: () => photo.reset() });
                }}
            >
                <Avatar user={user} className="avatar-large" />
                <div className="min-w-0 flex-1 basis-60">
                    <FilePicker
                        label={t('settings.photo_file')}
                        name="avatar"
                        accept="image/jpeg,image/png,image/webp"
                        maxBytes={2 * 1024 * 1024}
                        hint={t('settings.avatar_hint')}
                        value={photo.data.avatar}
                        onChange={(file) => photo.setData('avatar', file)}
                        error={photo.errors.avatar}
                        preview
                    />
                </div>
                <div className="flex flex-wrap gap-2">
                    <Button icon="upload" busy={photo.processing} disabled={!photo.data.avatar}>
                        {t('settings.upload')}
                    </Button>
                    {user.avatarUrl && (
                        <Button type="button" variant="secondary" icon="delete" onClick={() => setRemoving(true)}>
                            {t('settings.remove_photo')}
                        </Button>
                    )}
                </div>
            </FormCard>

            <FormCard
                title={t('settings.profile')}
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
                <Link href="/settings/name" className="link">
                    <AppIcon name="at" />
                    {t('settings.name')}
                </Link>
                <GenderAndBirthDate
                    birthDateRequired
                    birthDate={form.data.birth_date}
                    gender={form.data.gender}
                    errors={form.errors}
                    onBirthDate={(value) => {
                        form.setData('birth_date', value);
                        // Checked once the chosen date is in the form.
                        setTimeout(() => form.validate('birth_date'));
                    }}
                    onGender={(value) => form.setData('gender', value)}
                />
                <Field
                    label={t('field.bio')}
                    name="bio"
                    onBlur={() => form.validate('bio')}
                    icon="about"
                    value={form.data.bio}
                    onChange={(event) => form.setData('bio', event.target.value)}
                    error={form.errors.bio}
                />
                <fieldset>
                    <legend className="title-card">{t('settings.visibility')}</legend>
                    <div className="form-pair">
                        {(
                            [
                                ['card', 'card_audience', 'audience.card'],
                                ['bio', 'bio_audience', 'field.bio'],
                                ['birth_date', 'birth_date_audience', 'field.birth_date'],
                                ['gender', 'gender_audience', 'field.gender'],
                            ] as const
                        ).map(([part, name, label]) => (
                            <div key={name}>
                                <AudienceSelect
                                    name={name}
                                    label={t(label)}
                                    value={form.data[name]}
                                    onChange={(value) => form.setData(name, value)}
                                />
                                <ReachLine asked={reach} part={part} />
                            </div>
                        ))}
                    </div>
                </fieldset>
                <LiveCheck busy={form.validating} />
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <section className="card-body form-stack">
                <h2 className="title-card">{t('settings.preview')}</h2>
                {audiences.map((audience) => {
                    const card = previews[audience];

                    return (
                        <section key={audience} aria-label={t(`audience.${audience}`)}>
                            <h3 className="font-semibold">{t(`audience.${audience}`)}</h3>
                            {card ? <ProfileDetails card={card} /> : <p className="muted">{t('profile.hidden')}</p>}
                        </section>
                    );
                })}
            </section>
        </>
    );
}

ProfileSettings.layout = inSettings((_, t) => t('settings.profile'));
