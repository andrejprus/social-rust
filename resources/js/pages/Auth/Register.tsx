import { Link, useForm } from '@inertiajs/react';
import { useState } from 'react';

import { Form } from '../../components/Form';
import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { Checkbox } from '../../components/Choice';
import { LiveCheck } from '../../components/LiveCheck';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import { suggestEmail } from '../../lib/emailTypo';
import { useT } from '../../lib/i18n';
import { useRetranslatedErrors } from '../../lib/retranslate';
import { inGuest } from '../../layouts/frames';

export default function Register({
    minimumAge,
    passwordPolicy,
}: {
    minimumAge: number;
    passwordPolicy: PasswordPolicy;
}) {
    const t = useT();
    // Fields are checked as they are left; sending the form checks all of them again.
    const form = useForm('post', '/register', {
        first_name: '',
        last_name: '',
        email: '',
        password: '',
        password_confirmation: '',
        birth_date: '',
        gender: '',
        terms: false,
        newsletter: false,
    });
    const [leftEmail, setLeftEmail] = useState('');
    useRetranslatedErrors(form.errors, form.setError);
    // Offered for the address as it was left, and gone as soon as it is edited.
    const meant = leftEmail === form.data.email ? suggestEmail(leftEmail) : null;
    const fullName = `${form.data.first_name.trim()} ${form.data.last_name.trim()}`.trim();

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
                <div className="form-pair">
                    <Field
                        label={t('field.first_name')}
                        name="first_name"
                        onBlur={() => form.validate('first_name')}
                        icon="user"
                        autoComplete="given-name"
                        required
                        maxLength={100}
                        value={form.data.first_name}
                        onChange={(event) => form.setData('first_name', event.target.value)}
                        error={form.errors.first_name}
                    />
                    <Field
                        label={t('field.last_name_optional')}
                        name="last_name"
                        onBlur={() => form.validate('last_name')}
                        icon="user"
                        autoComplete="family-name"
                        maxLength={100}
                        value={form.data.last_name}
                        onChange={(event) => form.setData('last_name', event.target.value)}
                        error={form.errors.last_name}
                    />
                </div>
                {fullName && (
                    <p className="muted break-words" aria-live="polite">
                        {t('auth.friends_see', { name: fullName })}
                    </p>
                )}
                <Field
                    label={t('field.email')}
                    name="email"
                    onBlur={() => {
                        setLeftEmail(form.data.email);
                        form.validate('email');
                    }}
                    icon="mail"
                    type="email"
                    autoComplete="username"
                    required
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
                    onBlur={() => form.validate('password')}
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={[form.data.email, form.data.first_name, form.data.last_name, fullName]}
                    value={form.data.password}
                    onChange={(value) => form.setData('password', value)}
                    error={form.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    onBlur={() => form.validate('password_confirmation')}
                    autoComplete="new-password"
                    required
                    repeats={form.data.password}
                    value={form.data.password_confirmation}
                    onChange={(value) => form.setData('password_confirmation', value)}
                    error={form.errors.password_confirmation}
                />
                <p className="muted">{t('auth.age_rule', { age: minimumAge })}</p>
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
                <LiveCheck busy={form.validating} />
                <Button icon="user-plus" busy={form.processing} className="w-full">
                    {t('auth.create_account')}
                </Button>
            </Form>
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
