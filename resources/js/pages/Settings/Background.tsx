import { router, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { AudienceSelect } from '../../components/AudienceSelect';
import { Checkbox } from '../../components/Choice';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { Select } from '../../components/Select';
import { Button, ErrorText, Field } from '../../components/ui';
import { inSettings } from '../../layouts/frames';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { Audience } from '../../types';

export interface Entry {
    id: number;
    text: string;
    current: boolean;
}

interface Held {
    cities: Entry[];
    studies: Entry[];
    jobs: Entry[];
    languages: Entry[];
    interests: string[];
}

interface Choices {
    cityAudience: Audience;
    educationAudience: Audience;
    workAudience: Audience;
    professionAudience: Audience;
    languagesAudience: Audience;
    interestsAudience: Audience;
    profession: string | null;
    suggestByProfession: boolean;
}

const base = '/settings/profile/background';

export default function Background({
    held,
    choices,
    offeredInterests,
    offeredLanguages,
}: {
    held: Held;
    choices: Choices;
    offeredInterests: string[];
    offeredLanguages: string[];
}) {
    const t = useT();

    return (
        <>
            <p className="muted">{t('background.intro')}</p>
            <Shared choices={choices} interests={held.interests} offered={offeredInterests} />
            <Entries kind="cities" title="background.city" icon="map-pin" entries={held.cities}>
                <AddCity />
            </Entries>
            <Entries kind="studies" title="background.education" icon="school" entries={held.studies}>
                <AddStudy />
            </Entries>
            <Entries kind="jobs" title="background.work" icon="briefcase" entries={held.jobs}>
                <AddJob />
            </Entries>
            <Entries kind="languages" title="background.languages" icon="language" entries={held.languages}>
                <AddLanguage offered={offeredLanguages} />
            </Entries>
        </>
    );
}

Background.layout = inSettings((_, t) => t('background.title'));

/** The entries of one kind, each removable, with the form that adds another. */
function Entries({
    kind,
    title,
    icon,
    entries,
    children,
}: {
    kind: string;
    title: Key;
    icon: IconName;
    entries: Entry[];
    children: React.ReactNode;
}) {
    const t = useT();
    const id = useId();
    const action = useAction<number>();

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card label-icon">
                <AppIcon name={icon} />
                {t(title)}
            </h2>
            {entries.length === 0 ? (
                <p className="muted">{t('background.empty')}</p>
            ) : (
                <ul className="rows">
                    {entries.map((entry) => (
                        <li key={entry.id} className="row flex-wrap">
                            <span className="min-w-0 flex-1 basis-40 break-words">{entry.text}</span>
                            <Button
                                type="button"
                                variant="secondary"
                                icon="delete"
                                busy={action.running === entry.id}
                                aria-label={t('background.remove_label', { name: entry.text })}
                                onClick={() =>
                                    router.delete(
                                        `${base}/${kind}/${entry.id}`,
                                        action.track(entry.id, { preserveScroll: true }),
                                    )
                                }
                            >
                                {t('background.remove')}
                            </Button>
                        </li>
                    ))}
                </ul>
            )}
            {children}
        </section>
    );
}

function Shared({ choices, interests, offered }: { choices: Choices; interests: string[]; offered: string[] }) {
    const t = useT();
    const form = useForm({
        city_audience: choices.cityAudience,
        education_audience: choices.educationAudience,
        work_audience: choices.workAudience,
        profession_audience: choices.professionAudience,
        languages_audience: choices.languagesAudience,
        interests_audience: choices.interestsAudience,
        profession: choices.profession ?? '',
        interests,
        suggest_by_profession: choices.suggestByProfession,
        confirm_widening: false,
    });
    const errors = form.errors as Partial<Record<string, string>>;
    const save = (confirmed: boolean) => {
        form.transform((data) => ({ ...data, confirm_widening: confirmed }));
        form.put(base, { preserveScroll: true });
    };
    const audienceFields = [
        ['city_audience', 'background.city'],
        ['education_audience', 'background.education'],
        ['work_audience', 'background.work'],
        ['profession_audience', 'background.profession'],
        ['languages_audience', 'background.languages'],
        ['interests_audience', 'background.interests'],
    ] as const;

    return (
        <FormCard
            title={t('background.choices_title')}
            onSubmit={() => save(false)}
            after={
                <ConfirmDialog
                    open={Boolean(errors.confirm_widening)}
                    title={t('privacy.widening_title')}
                    text={errors.confirm_widening ?? ''}
                    confirmLabel={t('privacy.widening_confirm')}
                    icon="everyone"
                    variant="primary"
                    busy={form.processing}
                    onClose={() => form.clearErrors()}
                    onConfirm={() => save(true)}
                />
            }
        >
            <Field
                label={t('background.profession')}
                name="profession"
                icon="briefcase"
                maxLength={100}
                value={form.data.profession}
                onChange={(event) => form.setData('profession', event.target.value)}
                error={errors.profession}
            />
            <Checkbox
                label={t('background.suggest_by_profession')}
                name="suggest_by_profession"
                checked={form.data.suggest_by_profession}
                onChange={(event) => form.setData('suggest_by_profession', event.target.checked)}
            />
            <fieldset>
                <legend className="label">{t('background.interests')}</legend>
                <div className="form-pair">
                    {offered.map((key) => (
                        <Checkbox
                            key={key}
                            label={t(`interest.${key}` as Key)}
                            checked={form.data.interests.includes(key)}
                            onChange={(event) =>
                                form.setData(
                                    'interests',
                                    event.target.checked
                                        ? [...form.data.interests, key]
                                        : form.data.interests.filter((other) => other !== key),
                                )
                            }
                        />
                    ))}
                </div>
                <ErrorText>{errors.interests}</ErrorText>
            </fieldset>
            <fieldset>
                <legend className="title-card">{t('background.who')}</legend>
                <div className="form-pair">
                    {audienceFields.map(([name, label]) => (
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
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}

/** The two years of an entry, typed as numbers. */
function Years({
    from,
    to,
    errors,
    onChange,
}: {
    from: string;
    to: string;
    errors: Partial<Record<string, string>>;
    onChange: (name: 'from_year' | 'to_year', value: string) => void;
}) {
    const t = useT();

    return (
        <div className="form-pair">
            {(
                [
                    ['from_year', 'background.from_year', from],
                    ['to_year', 'background.to_year', to],
                ] as const
            ).map(([name, label, value]) => (
                <Field
                    key={name}
                    label={t(label)}
                    name={name}
                    icon="calendar"
                    inputMode="numeric"
                    maxLength={4}
                    value={value}
                    onChange={(event) => onChange(name, event.target.value.replace(/\D/g, ''))}
                    error={errors[name]}
                />
            ))}
        </div>
    );
}

function AddCity() {
    const t = useT();
    const form = useForm({ city: '', region: '', country: '', from_year: '', to_year: '' });
    const errors = form.errors as Partial<Record<string, string>>;
    const fields = [
        ['city', 'background.city_name', 'map-pin'],
        ['region', 'background.region', 'map-pin'],
        ['country', 'background.country', 'everyone'],
    ] as const;

    return (
        <FormCard
            title={t('background.add_city')}
            onSubmit={() => form.post(`${base}/cities`, { preserveScroll: true, onSuccess: () => form.reset() })}
        >
            {fields.map(([name, label, icon]) => (
                <Field
                    key={name}
                    label={t(label)}
                    name={name}
                    icon={icon}
                    maxLength={100}
                    value={form.data[name]}
                    onChange={(event) => form.setData(name, event.target.value)}
                    error={errors[name]}
                />
            ))}
            <Years
                from={form.data.from_year}
                to={form.data.to_year}
                errors={errors}
                onChange={(name, value) => form.setData(name, value)}
            />
            <ErrorText>{errors.entry}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('background.add')}
            </Button>
        </FormCard>
    );
}

function AddStudy() {
    const t = useT();
    const form = useForm({ stage: 'university', institution: '', faculty: '', from_year: '', to_year: '' });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <FormCard
            title={t('background.add_study')}
            onSubmit={() => form.post(`${base}/studies`, { preserveScroll: true, onSuccess: () => form.reset() })}
        >
            <Select
                label={t('background.stage')}
                name="stage"
                icon="school"
                value={form.data.stage}
                options={[
                    { value: 'school', label: t('background.stage_school'), icon: 'school' },
                    { value: 'university', label: t('background.stage_university'), icon: 'learning' },
                ]}
                onChange={(value) => form.setData('stage', value)}
                error={errors.stage}
            />
            <Field
                label={t('background.institution')}
                name="institution"
                icon="school"
                maxLength={150}
                value={form.data.institution}
                onChange={(event) => form.setData('institution', event.target.value)}
                error={errors.institution}
            />
            <Field
                label={t('background.faculty')}
                name="faculty"
                icon="learning"
                maxLength={150}
                value={form.data.faculty}
                onChange={(event) => form.setData('faculty', event.target.value)}
                error={errors.faculty}
            />
            <Years
                from={form.data.from_year}
                to={form.data.to_year}
                errors={errors}
                onChange={(name, value) => form.setData(name, value)}
            />
            <ErrorText>{errors.entry}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('background.add')}
            </Button>
        </FormCard>
    );
}

function AddJob() {
    const t = useT();
    const form = useForm({ organization: '', title: '', from_year: '', to_year: '' });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <FormCard
            title={t('background.add_job')}
            onSubmit={() => form.post(`${base}/jobs`, { preserveScroll: true, onSuccess: () => form.reset() })}
        >
            <Field
                label={t('background.organization')}
                name="organization"
                icon="briefcase"
                maxLength={150}
                value={form.data.organization}
                onChange={(event) => form.setData('organization', event.target.value)}
                error={errors.organization}
            />
            <Field
                label={t('background.job_title')}
                name="title"
                icon="edit"
                maxLength={100}
                value={form.data.title}
                onChange={(event) => form.setData('title', event.target.value)}
                error={errors.title}
            />
            <Years
                from={form.data.from_year}
                to={form.data.to_year}
                errors={errors}
                onChange={(name, value) => form.setData(name, value)}
            />
            <ErrorText>{errors.entry}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('background.add')}
            </Button>
        </FormCard>
    );
}

function AddLanguage({ offered }: { offered: string[] }) {
    const t = useT();
    const form = useForm({ code: offered[0] ?? '', native: false });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <FormCard
            title={t('background.add_language')}
            onSubmit={() => form.post(`${base}/languages`, { preserveScroll: true, onSuccess: () => form.reset() })}
        >
            <Select
                label={t('background.language')}
                name="code"
                icon="language"
                value={form.data.code}
                options={offered.map((code) => ({
                    value: code,
                    label: t(`language.${code}` as Key),
                    icon: 'language',
                }))}
                onChange={(value) => form.setData('code', value)}
                error={errors.code}
            />
            <Checkbox
                label={t('background.native')}
                name="native"
                checked={form.data.native}
                onChange={(event) => form.setData('native', event.target.checked)}
            />
            <ErrorText>{errors.entry}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('background.add')}
            </Button>
        </FormCard>
    );
}
