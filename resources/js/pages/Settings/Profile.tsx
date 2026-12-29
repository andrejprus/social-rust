import { router, useForm, usePage } from '@inertiajs/react';
import { useId } from 'react';

import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { Avatar, Button, ErrorText, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function ProfileSettings() {
    const t = useT();
    const user = usePage().props.user!;
    const fileId = useId();
    const photo = useForm<{ avatar: File | null }>({ avatar: null });
    const form = useForm<{ first_name: string; last_name: string; birth_date: string; gender: string }>({
        first_name: user.firstName,
        last_name: user.lastName,
        birth_date: user.birthDate ?? '',
        gender: user.gender ?? '',
    });

    return (
        <SettingsLayout title={t('settings.profile')}>
            <section className="card-body">
                <h2 className="title-card">{t('field.avatar')}</h2>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        const element = event.currentTarget;
                        photo.post('/settings/avatar', {
                            preserveScroll: true,
                            onSuccess: () => {
                                photo.reset();
                                element.reset();
                            },
                        });
                    }}
                    className="flex flex-wrap items-center gap-3"
                >
                    <Avatar user={user} className="avatar-large" />
                    <div className="min-w-0">
                        <label htmlFor={fileId} className="mb-1 block text-sm">
                            {t('settings.avatar_hint')}
                        </label>
                        <input
                            id={fileId}
                            name="avatar"
                            type="file"
                            accept="image/jpeg,image/png,image/webp"
                            required
                            onChange={(event) => photo.setData('avatar', event.target.files?.[0] ?? null)}
                            className="file-input"
                        />
                        <ErrorText>{photo.errors.avatar}</ErrorText>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        <Button disabled={photo.processing}>{t('settings.upload')}</Button>
                        {user.avatarUrl && (
                            <Button
                                type="button"
                                variant="secondary"
                                onClick={() => router.delete('/settings/avatar', { preserveScroll: true })}
                            >
                                {t('settings.remove_photo')}
                            </Button>
                        )}
                    </div>
                </form>
            </section>

            <section className="card-body">
                <h2 className="title-card">{t('settings.profile')}</h2>
                <form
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
                            autoComplete="family-name"
                            required
                            maxLength={100}
                            value={form.data.last_name}
                            onChange={(event) => form.setData('last_name', event.target.value)}
                            error={form.errors.last_name}
                        />
                    </div>
                    <GenderAndBirthDate
                        birthDate={form.data.birth_date}
                        gender={form.data.gender}
                        errors={form.errors}
                        onBirthDate={(value) => form.setData('birth_date', value)}
                        onGender={(value) => form.setData('gender', value)}
                    />
                    <Button disabled={form.processing}>{t('common.save')}</Button>
                </form>
            </section>
        </SettingsLayout>
    );
}
