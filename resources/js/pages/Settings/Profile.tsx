import { router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AudienceSelect, audiences } from '../../components/AudienceSelect';
import { ProfileDetails } from '../../components/ProfileDetails';
import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { ConfirmDialog } from '../../components/Dialog';
import { FilePicker } from '../../components/FilePicker';
import { Avatar, Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';
import type { Audience, PublicCard } from '../../types';

interface Editable {
    handle: string;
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
    const photo = useForm<{ avatar: File | null }>({ avatar: null });
    const form = useForm({
        first_name: user.firstName,
        last_name: user.lastName,
        birth_date: user.birthDate ?? '',
        gender: user.gender ?? '',
        handle: profile.handle,
        bio: profile.bio ?? '',
        card_audience: profile.cardAudience,
        bio_audience: profile.bioAudience,
        birth_date_audience: profile.birthDateAudience,
        gender_audience: profile.genderAudience,
    });

    return (
        <SettingsLayout title={t('settings.profile')}>
            <section className="card-body">
                <h2 className="title-card">{t('field.avatar')}</h2>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        photo.post('/settings/avatar', { preserveScroll: true, onSuccess: () => photo.reset() });
                    }}
                    className="flex flex-wrap items-center gap-3"
                >
                    <Avatar user={user} className="avatar-large" />
                    <div className="min-w-0 flex-1 basis-60">
                        <FilePicker
                            label={t('field.avatar')}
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
                        <Button icon="upload" disabled={photo.processing || !photo.data.avatar}>
                            {t('settings.upload')}
                        </Button>
                        {user.avatarUrl && (
                            <Button type="button" variant="secondary" icon="delete" onClick={() => setRemoving(true)}>
                                {t('settings.remove_photo')}
                            </Button>
                        )}
                    </div>
                </form>
                <ConfirmDialog
                    open={removing}
                    title={t('confirm.remove_photo_title')}
                    text={t('confirm.remove_photo_text')}
                    confirmLabel={t('settings.remove_photo')}
                    icon="delete"
                    onClose={() => setRemoving(false)}
                    onConfirm={() =>
                        router.delete('/settings/avatar', { preserveScroll: true, onFinish: () => setRemoving(false) })
                    }
                />
            </section>

            <section className="card-body">
                <h2 className="title-card">{t('settings.profile')}</h2>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.put('/settings/profile', { preserveScroll: true });
                    }}
                    className="form-stack"
                >
                    <div className="form-pair">
                        <Field
                            label={t('field.first_name')}
                            name="first_name"
                            icon="user"
                            autoComplete="given-name"
                            required
                            maxLength={100}
                            value={form.data.first_name}
                            onChange={(event) => form.setData('first_name', event.target.value)}
                            error={form.errors.first_name}
                        />
                        <Field
                            label={t('field.last_name')}
                            name="last_name"
                            icon="user"
                            autoComplete="family-name"
                            required
                            maxLength={100}
                            value={form.data.last_name}
                            onChange={(event) => form.setData('last_name', event.target.value)}
                            error={form.errors.last_name}
                        />
                    </div>
                    <GenderAndBirthDate
                        birthDateRequired
                        birthDate={form.data.birth_date}
                        gender={form.data.gender}
                        errors={form.errors}
                        onBirthDate={(value) => form.setData('birth_date', value)}
                        onGender={(value) => form.setData('gender', value)}
                    />
                    <Field
                        label={t('field.handle')}
                        name="handle"
                        icon="user"
                        autoCapitalize="none"
                        value={form.data.handle}
                        onChange={(event) => form.setData('handle', event.target.value)}
                        error={form.errors.handle}
                    />
                    <Field
                        label={t('field.bio')}
                        name="bio"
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
                                    ['card_audience', 'audience.card'],
                                    ['bio_audience', 'field.bio'],
                                    ['birth_date_audience', 'field.birth_date'],
                                    ['gender_audience', 'field.gender'],
                                ] as const
                            ).map(([name, label]) => (
                                <AudienceSelect
                                    key={name}
                                    name={name}
                                    label={t(label)}
                                    value={form.data[name]}
                                    onChange={(value) => form.setData(name, value)}
                                />
                            ))}
                        </div>
                    </fieldset>
                    <Button icon="save" disabled={form.processing}>
                        {t('common.save')}
                    </Button>
                </form>
            </section>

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
        </SettingsLayout>
    );
}
