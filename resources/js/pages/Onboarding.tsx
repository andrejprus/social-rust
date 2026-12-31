import { GenderSelect } from '../components/GenderAndBirthDate';
import { router, useForm, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState, type ReactNode } from 'react';

import { AudienceSelect } from '../components/AudienceSelect';
import { Form } from '../components/Form';
import { ProfileDetails } from '../components/ProfileDetails';
import { AppIcon } from '../components/AppIcon';
import { Checkbox } from '../components/Choice';
import { HandleField } from '../components/HandleField';
import { LiveCheck } from '../components/LiveCheck';
import { Pending } from '../components/Loading';
import { ReachLine, useReach } from '../components/Reach';
import { Button, ErrorText, Field, TextArea } from '../components/ui';
import { useAction } from '../lib/action';
import { useT, type Key } from '../lib/i18n';
import type { Audience, ProfilePart, PublicCard } from '../types';
import { inGuest } from '../layouts/frames';

const steps = ['basics', 'about', 'privacy', 'summary'] as const;
type Step = (typeof steps)[number];

interface Fields {
    first_name: string;
    last_name: string;
    handle: string;
    bio: string;
    gender: string;
    card_audience: Audience;
    bio_audience: Audience;
    birth_date_audience: Audience;
    gender_audience: Audience;
}

const stepFields: Record<Step, (keyof Fields)[]> = {
    basics: ['first_name', 'last_name', 'handle'],
    about: ['bio', 'gender'],
    privacy: ['card_audience', 'bio_audience', 'birth_date_audience', 'gender_audience'],
    summary: [],
};
const audienceLabels: [keyof Fields, Key, ProfilePart][] = [
    ['card_audience', 'audience.card', 'card'],
    ['bio_audience', 'field.bio', 'bio'],
    ['birth_date_audience', 'field.birth_date', 'birth_date'],
    ['gender_audience', 'field.gender', 'gender'],
];

interface Draft {
    version: number;
    step: Step;
    savedAt: string;
    requiredDone: number;
    requiredTotal: number;
    fields: Fields;
}

interface Questionnaire {
    draft: Draft;
    registration: { email: string; birthDate: string | null };
    preview: { guest: PublicCard | null; member: PublicCard | null; friend: PublicCard | null };
}

type Movement = { autosave: true } | { to?: Step };
type Request = { step: Step; movement: Movement; skip?: boolean };

/** What is being sent, so only the button that asked spins; autosave has its own status line. */
type Sending = 'autosave' | 'next' | 'back' | 'skip' | 'finish';

const focusField = (name: string) =>
    requestAnimationFrame(() =>
        document.querySelector<HTMLElement>(`[data-field="${name}"] :is(input, select, textarea, button)`)?.focus(),
    );

const focusFirstError = (errors: Record<string, string>) => {
    const first = [...steps.flatMap((step) => stepFields[step]), 'confirmed', 'interests'].find((name) => errors[name]);
    if (first) focusField(first);
};

export default function Onboarding(props: Partial<Questionnaire> & { interests?: string[] }) {
    const t = useT();
    const action = useAction();

    return (
        <>
            {props.interests ? (
                <Interests offered={props.interests} />
            ) : (
                <ProfileQuestions {...(props as Questionnaire)} />
            )}
            <Button
                type="button"
                variant="link"
                icon="logout"
                busy={action.running !== null}
                onClick={() => router.post('/logout', {}, action.track('logout'))}
            >
                {t('auth.logout')}
            </Button>
        </>
    );
}

function ProfileQuestions({ draft, registration, preview }: Questionnaire) {
    const t = useT();
    const { errors, locale } = usePage().props;
    const [edits, setEdits] = useState<Partial<Fields>>({});
    const [sending, setSending] = useState<Sending | null>(null);
    const busy = sending !== null;
    const [queued, setQueued] = useState<Request | null>(null);
    const [conflict, setConflict] = useState<Request | null>(null);
    const [confirmed, setConfirmed] = useState(false);
    const [example, setExample] = useState(false);
    const [savedAt, setSavedAt] = useState('');
    const focusNext = useRef<string | null>(null);
    const heading = useRef<HTMLHeadingElement>(null);
    const shownStep = useRef(draft.step);
    // The input a request could not save is not sent again until it changes.
    const latestEdits = useRef(edits);
    latestEdits.current = edits;
    const refused = useRef<Partial<Fields> | null>(null);
    const values: Fields = { ...draft.fields, ...edits };
    const step = draft.step;
    const position = steps.indexOf(step);
    // The server trims text, so spaces typed at the ends are not a change.
    const pending = (Object.keys(edits) as (keyof Fields)[]).some((name) => edits[name]?.trim() !== draft.fields[name]);

    const set = <K extends keyof Fields>(name: K, value: Fields[K]) =>
        setEdits((current) => ({ ...current, [name]: value }));

    // One request at a time, each carrying the version the previous one produced.
    const send = ({ step: of, movement, skip }: Request) => {
        // Skipping leaves the stored values as they are.
        const from = skip ? draft.fields : values;
        const sent = Object.fromEntries(stepFields[of].map((name) => [name, from[name]]));
        let saved = false;
        setSending(
            'autosave' in movement
                ? 'autosave'
                : skip
                  ? 'skip'
                  : steps.indexOf(movement.to ?? steps[steps.length - 1]) < steps.indexOf(of)
                    ? 'back'
                    : 'next',
        );
        router.patch(
            `/onboarding/${of}`,
            { ...sent, ...movement, version: draft.version },
            {
                preserveScroll: true,
                preserveState: true,
                showProgress: !('autosave' in movement),
                onSuccess: () => {
                    saved = true;
                    setConflict(null);
                    // What was typed while the request ran stays unsent.
                    setEdits((current) => {
                        const rest = { ...current };
                        for (const name of stepFields[of]) {
                            const value = rest[name];
                            if (value === sent[name] && value === value?.trim()) delete rest[name];
                        }
                        return rest;
                    });
                },
                onError: (problems) => {
                    setQueued(null);
                    if (problems.version) setConflict({ step: of, movement, skip });
                    else focusFirstError(problems);
                },
                onFinish: () => {
                    if (!saved) refused.current = latestEdits.current;
                    setSending(null);
                },
            },
        );
    };
    const request = (next: Request) => {
        if (!busy) send(next);
        else if (!('autosave' in next.movement)) setQueued(next);
    };

    useEffect(() => {
        if (!busy && queued) {
            setQueued(null);
            send(queued);
        }
    }, [busy, queued]);

    useEffect(() => {
        if (!pending || busy || conflict || refused.current === edits) return;
        const timer = setTimeout(() => send({ step, movement: { autosave: true } }), 1200);
        return () => clearTimeout(timer);
    }, [edits, busy]);

    useEffect(() => {
        if (shownStep.current === step) return;
        shownStep.current = step;
        if (focusNext.current) focusField(focusNext.current);
        else heading.current?.focus();
        focusNext.current = null;
    }, [step]);

    // A confirmation belongs to the version it was given for.
    useEffect(() => setConfirmed(false), [draft.version]);

    // Formatted after mounting: only the browser knows the time zone.
    useEffect(() => {
        setSavedAt(
            new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'medium', timeStyle: 'medium' }).format(
                new Date(draft.savedAt),
            ),
        );
    }, [draft.savedAt, locale]);

    const go = (to?: Step) => request({ step, movement: { to } });
    const edit = (to: Step, field: string) => {
        focusNext.current = field;
        go(to);
    };
    const finish = () => {
        setSending('finish');
        router.post(
            '/onboarding/finish',
            { version: draft.version, confirmed },
            {
                preserveScroll: true,
                onError: focusFirstError,
                onFinish: () => setSending(null),
            },
        );
    };
    // A field is checked as it is left; the address has its own check while it is typed.
    const live = useForm('patch', '/onboarding/basics', { first_name: '', last_name: '', bio: '', version: 0 });
    const check = (name: 'first_name' | 'last_name' | 'bio') => {
        const { first_name, last_name, bio } = values;
        live.setData({ first_name, last_name, bio, version: draft.version });
        setTimeout(() => live.validate(name));
    };
    const required = (key: Key) => t('onboarding.required_label', { label: t(key) });
    const text = (name: 'first_name' | 'last_name' | 'bio') => ({
        name,
        value: values[name],
        // What was found while typing stands only for the words it was found in.
        error: errors[name] ?? (live.data[name] === values[name] ? live.errors[name] : undefined),
        onBlur: () => check(name),
    });
    const exampleCard: PublicCard = {
        id: 0,
        latinName: null,
        pronunciation: null,
        name: t('onboarding.example_name'),
        handle: t('onboarding.example_handle'),
        avatarUrl: null,
        bio: t('onboarding.example_bio'),
        birthDate: null,
        gender: null,
    };

    const rows: { field: string; to: Step; label: string; value: string }[] = [
        {
            field: 'first_name',
            to: 'basics',
            label: t('onboarding.name'),
            value: `${values.first_name} ${values.last_name}`,
        },
        { field: 'handle', to: 'basics', label: t('field.handle'), value: `/u/${values.handle}` },
        { field: 'bio', to: 'about', label: t('field.bio'), value: values.bio || t('onboarding.empty_value') },
        {
            field: 'gender',
            to: 'about',
            label: t('field.gender'),
            value: values.gender ? t(`gender.${values.gender}` as Key) : t('gender.unspecified'),
        },
        ...audienceLabels.map(([name, label]) => ({
            field: name,
            to: 'privacy' as const,
            label: `${t('onboarding.step_privacy')}: ${t(label)}`,
            value: t(`audience.${values[name] as Audience}`),
        })),
    ];

    return (
        <>
            <h1 className="title-page label-icon">
                <AppIcon name="list-check" />
                {t('onboarding.title')}
            </h1>
            <Form
                title={t('onboarding.step_position', {
                    current: position + 1,
                    total: steps.length,
                    name: t(`onboarding.step_${step}`),
                })}
                headingRef={heading}
                intro={
                    <>
                        <p className="muted">
                            {t('onboarding.required_progress', {
                                done: draft.requiredDone,
                                total: draft.requiredTotal,
                            })}
                        </p>
                        <div className="muted">
                            <Pending busy={busy} label={t('onboarding.saving')}>
                                <p role="status">{savedAt && t('onboarding.saved_at', { time: savedAt })}</p>
                            </Pending>
                        </div>
                        {conflict && (
                            <div className="form-stack" role="alert">
                                <p className="field-error">{t('onboarding.stale')}</p>
                                <div className="form-pair">
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        onClick={() => {
                                            setEdits({});
                                            setConflict(null);
                                        }}
                                    >
                                        {t('onboarding.use_saved')}
                                    </Button>
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        busy={busy}
                                        onClick={() => {
                                            setConflict(null);
                                            send(conflict);
                                        }}
                                    >
                                        {t('onboarding.keep_mine')}
                                    </Button>
                                </div>
                            </div>
                        )}
                        <ErrorText>{errors.step}</ErrorText>
                        {step === 'summary' && <ErrorText>{errors.version}</ErrorText>}
                    </>
                }
                onSubmit={() => {
                    if (step === 'summary') finish();
                    else go();
                }}
            >
                <LiveCheck busy={live.validating} />
                {step === 'basics' && (
                    <>
                        <p className="muted">{t('onboarding.required_note')}</p>
                        <p className="muted">{t('onboarding.purpose_name')}</p>
                        {(['first_name', 'last_name'] as const).map((name) => (
                            <div key={name} data-field={name}>
                                <Field
                                    {...text(name)}
                                    icon="user"
                                    label={
                                        name === 'first_name'
                                            ? required('field.display_name')
                                            : t('field.last_name_optional')
                                    }
                                    autoComplete={name === 'first_name' ? 'name' : 'family-name'}
                                    aria-required={name === 'first_name'}
                                    maxLength={100}
                                    onChange={(event) => set(name, event.target.value)}
                                />
                            </div>
                        ))}
                        <div data-field="handle">
                            <HandleField
                                label={required('field.handle')}
                                required
                                value={values.handle}
                                error={errors.handle}
                                onChange={(value) => set('handle', value)}
                            />
                        </div>
                        <p className="muted">
                            {t('onboarding.purpose_handle')} {t('validation_rule.handle_format')}
                        </p>
                        {values.handle && (
                            <p className="muted break-all">{t('onboarding.address', { handle: values.handle })}</p>
                        )}
                    </>
                )}
                {step === 'about' && (
                    <>
                        <div data-field="bio">
                            <TextArea
                                {...text('bio')}
                                icon="about"
                                label={t('field.bio')}
                                maxLength={500}
                                onChange={(event) => set('bio', event.target.value)}
                            />
                        </div>
                        <p className="muted">{t('onboarding.purpose_bio')}</p>
                        <div data-field="gender">
                            <GenderSelect
                                value={values.gender}
                                error={errors.gender}
                                onChange={(value) => set('gender', value)}
                            />
                        </div>
                    </>
                )}
                {step === 'privacy' && (
                    <PrivacyStep values={values} required={required} onChange={(name, value) => set(name, value)} />
                )}
                {step === 'summary' && (
                    <>
                        <dl className="form-stack">
                            {rows.map((row) => (
                                <div key={row.field} data-field={row.field} className="flex items-center gap-2">
                                    <div className="min-w-0 flex-1">
                                        <dt className="muted">{row.label}</dt>
                                        <dd className="break-words">{row.value}</dd>
                                        <ErrorText>{errors[row.field]}</ErrorText>
                                    </div>
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        aria-label={t('onboarding.edit_item', { item: row.label })}
                                        onClick={() => edit(row.to, row.field)}
                                    >
                                        {t('onboarding.edit')}
                                    </Button>
                                </div>
                            ))}
                        </dl>
                        <p className="muted break-words">
                            {[registration.email, registration.birthDate].filter(Boolean).join(' · ')}
                            <br />
                            {t('onboarding.from_registration')}
                        </p>
                        <Preview title={t('onboarding.preview_guest')} card={preview.guest} />
                        <Preview title={t('onboarding.preview_member')} card={preview.member} />
                        <Preview title={t('onboarding.preview_friend')} card={preview.friend} />
                        <div data-field="confirmed">
                            <Checkbox
                                label={required('onboarding.confirm_public')}
                                name="confirmed"
                                checked={confirmed}
                                error={errors.confirmed}
                                onChange={(event) => setConfirmed(event.target.checked)}
                            />
                        </div>
                    </>
                )}
                <Button busy={sending === 'next' || sending === 'finish'} disabled={busy} className="w-full">
                    {t(step === 'summary' ? 'onboarding.finish' : 'onboarding.next')}
                </Button>
                {step === 'about' && (
                    <Button
                        type="button"
                        variant="secondary"
                        className="w-full"
                        busy={sending === 'skip'}
                        onClick={() => {
                            setEdits({});
                            request({ step, movement: { to: 'privacy' }, skip: true });
                        }}
                    >
                        {t('onboarding.skip')}
                    </Button>
                )}
                {position > 0 && (
                    <Button
                        type="button"
                        variant="secondary"
                        className="w-full"
                        icon="back"
                        busy={sending === 'back'}
                        onClick={() => go(steps[position - 1])}
                    >
                        {t('onboarding.back')}
                    </Button>
                )}
                {pending && (
                    <Button type="button" variant="secondary" className="w-full" onClick={() => setEdits({})}>
                        {t('onboarding.discard')}
                    </Button>
                )}
            </Form>
            <div>
                <Button type="button" variant="link" aria-expanded={example} onClick={() => setExample(!example)}>
                    {t(example ? 'onboarding.hide_example' : 'onboarding.show_example')}
                </Button>
            </div>
            {example && <Preview title={t('onboarding.example_title')} card={exampleCard} />}
        </>
    );
}

/** The audiences, each with how many people it would reach, counted before anything is published. */
function PrivacyStep({
    values,
    required,
    onChange,
}: {
    values: Fields;
    required: (key: Key) => string;
    onChange: (name: keyof Fields, value: Audience) => void;
}) {
    const t = useT();
    const reach = useReach({
        card: values.card_audience,
        bio: values.bio_audience,
        birth_date: values.birth_date_audience,
        gender: values.gender_audience,
    });

    return (
        <>
            <p className="muted">{t('onboarding.purpose_privacy')}</p>
            {audienceLabels.map(([name, label, part]) => (
                <div key={name} data-field={name}>
                    <AudienceSelect
                        name={name}
                        label={required(label)}
                        value={values[name] as Audience}
                        onChange={(value) => onChange(name, value)}
                    />
                    <ReachLine asked={reach} part={part} />
                </div>
            ))}
        </>
    );
}

function Preview({ title, card }: { title: string; card: PublicCard | null }) {
    const t = useT();
    let body: ReactNode = <p className="muted">{t('onboarding.preview_hidden')}</p>;
    if (card) {
        body = (
            <>
                <p className="break-words font-semibold">{card.name}</p>
                <p className="muted break-all">{`/u/${card.handle}`}</p>
                <ProfileDetails card={card} />
            </>
        );
    }

    return (
        <section aria-label={title}>
            <h3 className="title-card">{title}</h3>
            {body}
        </section>
    );
}

function Interests({ offered }: { offered: string[] }) {
    const t = useT();
    const { errors } = usePage().props;
    const [chosen, setChosen] = useState<string[]>([]);
    const action = useAction<'save' | 'skip'>();
    const busy = action.running !== null;
    const save = (name: 'save' | 'skip', interests: string[]) =>
        router.patch('/onboarding/interests', { interests }, action.track(name, { onError: focusFirstError }));

    return (
        <Form
            title={t('onboarding.interests_title')}
            level={1}
            intro={<p className="muted">{t('onboarding.purpose_interests')}</p>}
            onSubmit={() => {
                save('save', chosen);
            }}
        >
            <fieldset data-field="interests" className="grid grid-cols-2 gap-x-3">
                <legend className="sr-only">{t('onboarding.interests_title')}</legend>
                {offered.map((key) => (
                    <Checkbox
                        key={key}
                        label={t(`interest.${key}` as Key)}
                        name="interests"
                        value={key}
                        checked={chosen.includes(key)}
                        onChange={(event) =>
                            setChosen(event.target.checked ? [...chosen, key] : chosen.filter((it) => it !== key))
                        }
                    />
                ))}
            </fieldset>
            <ErrorText>{errors.interests}</ErrorText>
            <Button busy={action.running === 'save'} disabled={busy} className="w-full">
                {t('onboarding.interests_save')}
            </Button>
            <Button
                type="button"
                variant="secondary"
                busy={action.running === 'skip'}
                disabled={busy}
                className="w-full"
                onClick={() => save('skip', [])}
            >
                {t('onboarding.skip')}
            </Button>
        </Form>
    );
}

Onboarding.layout = inGuest((_, t) => ({ title: t('onboarding.title'), variant: 'focused' }));
