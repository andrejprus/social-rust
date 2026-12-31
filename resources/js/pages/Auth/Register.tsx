import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { Form } from '../../components/Form';
import { DatePicker } from '../../components/DatePicker';
import { Checkbox } from '../../components/Choice';
import { Dialog } from '../../components/Dialog';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, ErrorText, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { trimName } from '../../lib/displayName';
import { suggestEmail } from '../../lib/emailTypo';
import { useT } from '../../lib/i18n';
import { useRetranslatedErrors } from '../../lib/retranslate';
import { useSignUp } from '../../lib/signUp';
import { inGuest } from '../../layouts/frames';

export interface RegistrationPageProps {
    closed: string | null;
    age: { minimum: number; latest: string; version: string; zone: string; leapDay: 'march' | 'february' } | null;
    passwordPolicy: PasswordPolicy | null;
    terms: { version: string; locale: string; effectiveFrom: string } | null;
    marketingOffer: string | null;
}

export default function Register({ closed, age, passwordPolicy, terms, marketingOffer }: RegistrationPageProps) {
    const t = useT();
    const [reloading, setReloading] = useState(false);
    // Without cookies the server cannot tell that the form it gets back is the one it gave out.
    const [noCookies, setNoCookies] = useState(false);
    useEffect(() => setNoCookies(window.navigator.cookieEnabled === false), []);
    // Nothing is sent while the form is filled in: only sending it checks it.
    const form = useForm({
        display_name: '',
        email: '',
        password: '',
        password_confirmation: '',
        birth_date: '',
        terms_accepted: false,
        terms_version: terms?.version ?? '',
        terms_locale: terms?.locale ?? '',
        marketing_opt_in: false,
        marketing_offer: marketingOffer ?? '',
    });
    const sending = useSignUp(() => form.cancel());
    const attemptKey = useRef('');
    const edits = useRef(0);
    form.transform((data) => ({
        ...data,
        registration_attempt_id: attemptKey.current,
        policy_version: passwordPolicy?.version,
    }));
    const [leftEmail, setLeftEmail] = useState('');
    useRetranslatedErrors(form.errors, form.setError);
    // Another text, in another revision or language, is agreed to anew.
    useEffect(() => {
        const version = terms?.version ?? '';
        const locale = terms?.locale ?? '';
        if (form.data.terms_version !== version || form.data.terms_locale !== locale) {
            form.setData((data) => ({
                ...data,
                terms_accepted: false,
                terms_version: version,
                terms_locale: locale,
            }));
        }
    }, [terms?.version, terms?.locale]);
    useEffect(() => {
        const offer = marketingOffer ?? '';
        if (form.data.marketing_offer !== offer) {
            form.setData((data) => ({ ...data, marketing_opt_in: false, marketing_offer: offer }));
        }
    }, [marketingOffer]);
    // Offered for the address as it was left, and gone as soon as it is edited.
    const meant = leftEmail === form.data.email ? suggestEmail(leftEmail) : null;
    const name = trimName(form.data.display_name);
    const [aboutAge, setAboutAge] = useState(false);
    const refused = (form.errors as Record<string, string | undefined>).registration;
    const link = (document: string) => `/${document}?revision=${terms?.version}&locale=${terms?.locale}`;

    if (closed || !age || !terms) {
        return (
            <>
                <h1 className="title-page label-icon">
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </h1>
                <p role="status">{closed ?? t('registration.unavailable')}</p>
                {!closed && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="refresh"
                        busy={reloading}
                        className="w-full"
                        onClick={() =>
                            router.reload({ onStart: () => setReloading(true), onFinish: () => setReloading(false) })
                        }
                    >
                        {t('state.retry')}
                    </Button>
                )}
                <p className="text-center">
                    <Link href="/login" className="link">
                        <AppIcon name="login" />
                        {t('auth.have_account')}
                    </Link>
                </p>
            </>
        );
    }

    return (
        <>
            <Form
                title={t('auth.create_account')}
                level={1}
                action="/register"
                aria-busy={sending.busy || undefined}
                onSubmit={() => {
                    // No password is kept to tell one sending from another, only how often it was edited.
                    const key = sending.begin({
                        ...form.data,
                        password: edits.current,
                        password_confirmation: edits.current,
                    });
                    if (key === null) return;
                    attemptKey.current = key;
                    form.post('/register', {
                        onSuccess: () => {
                            sending.succeeded();
                            clearSecrets(form, 'password', 'password_confirmation');
                        },
                        // Kept when only other fields were refused, so they need no retyping.
                        onError: (errors) => {
                            sending.refused();
                            if (errors.password) clearSecrets(form, 'password', 'password_confirmation');
                            else if (errors.password_confirmation) clearSecrets(form, 'password_confirmation');
                        },
                        onNetworkError: () => sending.lost(),
                        onFinish: () => sending.finished(),
                    });
                }}
            >
                {noCookies && <ErrorText>{t('registration.cookies')}</ErrorText>}
                {refused && <ErrorText>{refused}</ErrorText>}
                <Field
                    label={t('field.display_name')}
                    name="display_name"
                    icon="user"
                    autoComplete="nickname"
                    required
                    hint={t('auth.name_hint')}
                    value={form.data.display_name}
                    onChange={(event) => form.setData('display_name', event.target.value)}
                    // Only once the field is left: rewriting it while typing moves the cursor.
                    onBlur={() => name !== form.data.display_name && form.setData('display_name', name)}
                    error={form.errors.display_name}
                />
                <div className="flex items-center gap-3">
                    <span className="avatar">
                        <AppIcon name="user" />
                    </span>
                    <p className="min-w-0 wrap-anywhere">
                        {name ? <bdi dir="auto">{name}</bdi> : <span className="muted">{t('auth.name_example')}</span>}
                    </p>
                </div>
                <Field
                    label={t('field.email')}
                    name="email"
                    onBlur={() => setLeftEmail(form.data.email)}
                    icon="mail"
                    type="email"
                    inputMode="email"
                    autoComplete="email"
                    autoCapitalize="none"
                    spellCheck={false}
                    required
                    hint={t('auth.email_purpose')}
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                {meant && (
                    <p role="status">
                        <Button type="button" variant="link" icon="mail" onClick={() => form.setData('email', meant)}>
                            {t('auth.email_did_you_mean', { email: meant })}
                        </Button>
                    </p>
                )}
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={form.data.email}
                    checking={form.processing}
                    value={form.data.password}
                    onChange={(value) => {
                        edits.current += 1;
                        form.setData('password', value);
                        form.clearErrors('password', 'password_confirmation');
                    }}
                    error={form.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    autoComplete="new-password"
                    required
                    repeats={form.data.password}
                    limit={passwordPolicy?.maxLength}
                    value={form.data.password_confirmation}
                    onChange={(value) => {
                        edits.current += 1;
                        form.setData('password_confirmation', value);
                        form.clearErrors('password_confirmation');
                    }}
                    error={form.errors.password_confirmation}
                />
                <DatePicker
                    icon="birthday"
                    label={t('field.birth_date')}
                    name="birth_date"
                    autoComplete="bday"
                    hint={`${t('registration.age.minimum', { age: age.minimum })} ${t('registration.age.purpose')}`}
                    value={form.data.birth_date}
                    onChange={(value) => form.setData('birth_date', value)}
                    error={form.errors.birth_date}
                />
                <p>
                    <Button type="button" variant="link" icon="about" onClick={() => setAboutAge(true)}>
                        {t('registration.age.details')}
                    </Button>
                </p>
                <div>
                    <Checkbox
                        label={t('auth.accept_terms')}
                        name="terms_accepted"
                        checked={form.data.terms_accepted}
                        onChange={(event) => form.setData('terms_accepted', event.target.checked)}
                        error={form.errors.terms_accepted ?? form.errors.terms_version}
                    />
                    <p className="consent-links">
                        <a href={link('terms')} target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="about" />
                            {t('document.terms')}
                        </a>
                        <a href="/privacy" target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="shield" />
                            {t('document.privacy')}
                        </a>
                    </p>
                    <p className="muted">
                        {t('registration.terms_revision', {
                            version: terms.version,
                            date: terms.effectiveFrom.slice(0, 10),
                        })}
                    </p>
                </div>
                {marketingOffer && (
                    <Checkbox
                        label={t('auth.newsletter')}
                        name="marketing_opt_in"
                        checked={form.data.marketing_opt_in}
                        onChange={(event) => form.setData('marketing_opt_in', event.target.checked)}
                    />
                )}
                <Button icon="user-plus" busy={sending.busy || form.processing} className="w-full">
                    {t('auth.create_account')}
                </Button>
                <p role="status" className="muted empty:hidden">
                    {sending.phase === 'awaiting_result' && t('registration.slow')}
                    {sending.phase === 'retryable' && t('registration.retry')}
                </p>
            </Form>
            <Dialog open={aboutAge} title={t('registration.age.details')} onClose={() => setAboutAge(false)}>
                <p>{t('registration.age.minimum', { age: age.minimum })}</p>
                <p>{t('registration.age.counted', { zone: age.zone })}</p>
                <p>{t(age.leapDay === 'march' ? 'registration.age.leap_march' : 'registration.age.leap_february')}</p>
            </Dialog>
            <p className="text-center">
                <Link href="/login" className="link">
                    <AppIcon name="login" />
                    {t('auth.have_account')}
                </Link>
            </p>
        </>
    );
}

Register.layout = inGuest((_, t) => ({ title: t('auth.create_account') }));
