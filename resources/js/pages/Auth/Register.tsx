import { Link, useForm } from '@inertiajs/react';
import { useState } from 'react';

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
import { inGuest } from '../../layouts/frames';

export default function Register({
    closed,
    age,
    passwordPolicy,
}: {
    closed: string | null;
    age: { minimum: number; latest: string; version: string; zone: string; leapDay: 'march' | 'february' } | null;
    passwordPolicy: PasswordPolicy;
}) {
    const t = useT();
    // Nothing is sent while the form is filled in: only sending it checks it.
    const form = useForm({
        display_name: '',
        email: '',
        password: '',
        password_confirmation: '',
        birth_date: '',
        terms: false,
        newsletter: false,
    });
    const [leftEmail, setLeftEmail] = useState('');
    useRetranslatedErrors(form.errors, form.setError);
    // Offered for the address as it was left, and gone as soon as it is edited.
    const meant = leftEmail === form.data.email ? suggestEmail(leftEmail) : null;
    const name = trimName(form.data.display_name);
    const [aboutAge, setAboutAge] = useState(false);
    const refused = (form.errors as Record<string, string | undefined>).registration;

    if (closed || !age) {
        return (
            <>
                <h1 className="title-page label-icon">
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </h1>
                <p role="status">{closed ?? t('registration.unavailable')}</p>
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
                onSubmit={() => {
                    form.post('/register', {
                        onSuccess: () => clearSecrets(form, 'password', 'password_confirmation'),
                        // Kept when only other fields were refused, so they need no retyping.
                        onError: (errors) => {
                            if (errors.password || errors.password_confirmation) {
                                clearSecrets(form, 'password', 'password_confirmation');
                            }
                        },
                    });
                }}
            >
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
                    login={[form.data.email, ...name.split(/\s+/), name]}
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    autoComplete="new-password"
                    required
                    repeats={form.data.password}
                    value={form.data.password_confirmation}
                    onChange={(value) => form.setData('password_confirmation', value)}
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
                        name="terms"
                        checked={form.data.terms}
                        onChange={(event) => form.setData('terms', event.target.checked)}
                        error={form.errors.terms}
                    />
                    <p className="consent-links">
                        <a href="/terms" target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="about" />
                            {t('document.terms')}
                        </a>
                        <a href="/privacy" target="_blank" rel="noreferrer" className="link">
                            <AppIcon name="shield" />
                            {t('document.privacy')}
                        </a>
                    </p>
                </div>
                <Checkbox
                    label={t('auth.newsletter')}
                    name="newsletter"
                    checked={form.data.newsletter}
                    onChange={(event) => form.setData('newsletter', event.target.checked)}
                />
                <Button icon="user-plus" busy={form.processing} className="w-full">
                    {t('auth.create_account')}
                </Button>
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
