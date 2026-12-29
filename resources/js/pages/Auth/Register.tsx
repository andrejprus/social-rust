import { Link, useForm } from '@inertiajs/react';

import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { Checkbox } from '../../components/Choice';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import { AppIcon } from '../../components/AppIcon';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function Register({
    minimumAge,
    passwordPolicy,
}: {
    minimumAge: number;
    passwordPolicy: PasswordPolicy;
}) {
    const t = useT();
    const form = useForm({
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
    const fullName = `${form.data.first_name.trim()} ${form.data.last_name.trim()}`.trim();

    return (
        <GuestLayout title={t('auth.create_account')}>
            <h1 className="title-page">{t('auth.create_account')}</h1>
            <form
                noValidate
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/register', {
                        onSuccess: () => clearSecrets(form, 'password', 'password_confirmation'),
                        onError: () => clearSecrets(form, 'password', 'password_confirmation'),
                    });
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
                        label={t('field.last_name_optional')}
                        name="last_name"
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
                    icon="mail"
                    type="email"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                    error={form.errors.email}
                />
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={form.data.email}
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
                <p className="muted">{t('auth.age_rule', { age: minimumAge })}</p>
                <GenderAndBirthDate
                    birthDateRequired
                    birthDate={form.data.birth_date}
                    gender={form.data.gender}
                    errors={form.errors}
                    onBirthDate={(value) => form.setData('birth_date', value)}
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
                <Button icon="user-plus" disabled={form.processing} className="w-full">
                    {t('auth.create_account')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/login" className="link">
                    <AppIcon name="login" />
                    {t('auth.have_account')}
                </Link>
            </p>
        </GuestLayout>
    );
}
