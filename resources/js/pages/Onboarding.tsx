import { router, useForm } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { AudienceSelect } from '../components/AudienceSelect';
import { Button, Field } from '../components/ui';
import GuestLayout from '../layouts/GuestLayout';
import { useT } from '../lib/i18n';
import type { Audience } from '../types';

interface Draft {
    version: number;
    handle: string | null;
    bio: string | null;
    cardAudience: Audience;
    bioAudience: Audience;
    birthDateAudience: Audience;
    genderAudience: Audience;
}

export default function Onboarding({ draft }: { draft: Draft }) {
    const t = useT();
    const [processing, setProcessing] = useState(false);
    const stored = {
        about: { handle: draft.handle ?? '', bio: draft.bio ?? '' },
        privacy: {
            card_audience: draft.cardAudience,
            bio_audience: draft.bioAudience,
            birth_date_audience: draft.birthDateAudience,
            gender_audience: draft.genderAudience,
        },
    };
    const about = useForm<typeof stored.about & { version?: number }>(stored.about);
    const privacy = useForm<typeof stored.privacy & { version?: number }>(stored.privacy);
    const stale = about.errors.version ?? privacy.errors.version;
    // After a change made elsewhere, show what is stored instead of the outdated input.
    useEffect(() => {
        if (stale) {
            about.setData(stored.about);
            privacy.setData(stored.privacy);
        }
    }, [stale, draft.version]);
    const options = { preserveScroll: true, preserveState: true };
    // The version the page was built from travels with every change.
    const versioned = <T extends object>(data: T) => ({ ...data, version: draft.version });

    return (
        <GuestLayout title={t('onboarding.title')}>
            <h1 className="text-xl font-bold">{t('onboarding.title')}</h1>
            {stale && (
                <p role="alert" className="field-error">
                    {stale}
                </p>
            )}
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    about.transform(versioned);
                    about.patch('/onboarding/about', options);
                }}
                className="form-stack"
            >
                <h2 className="title-card">{t('onboarding.about')}</h2>
                <Field
                    label={t('field.handle')}
                    name="handle"
                    icon="user"
                    autoComplete="nickname"
                    autoCapitalize="none"
                    value={about.data.handle}
                    onChange={(event) => about.setData('handle', event.target.value)}
                    error={about.errors.handle}
                />
                <p className="muted">{t('validation_rule.handle_format')}</p>
                <Field
                    label={t('field.bio')}
                    name="bio"
                    icon="about"
                    value={about.data.bio}
                    onChange={(event) => about.setData('bio', event.target.value)}
                    error={about.errors.bio}
                />
                <Button icon="save" disabled={about.processing} className="w-full">
                    {t('onboarding.save_about')}
                </Button>
            </form>
            <hr className="divider" />
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    privacy.transform(versioned);
                    privacy.patch('/onboarding/privacy', options);
                }}
                className="form-stack"
            >
                <h2 className="title-card">{t('onboarding.privacy')}</h2>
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
                        value={privacy.data[name]}
                        onChange={(value) => privacy.setData(name, value)}
                    />
                ))}
                <Button icon="save" disabled={privacy.processing} variant="secondary" className="w-full">
                    {t('onboarding.save_privacy')}
                </Button>
            </form>
            <hr className="divider" />
            <Button
                type="button"
                variant="success"
                icon="check"
                className="w-full"
                disabled={processing || !draft.handle}
                onClick={() =>
                    router.post(
                        '/onboarding/finish',
                        {},
                        { onStart: () => setProcessing(true), onFinish: () => setProcessing(false) },
                    )
                }
            >
                {t('onboarding.finish')}
            </Button>
            <Button type="button" variant="link" icon="logout" onClick={() => router.post('/logout')}>
                {t('auth.logout')}
            </Button>
        </GuestLayout>
    );
}
