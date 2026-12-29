import { Link, useForm } from '@inertiajs/react';

import { GenderAndBirthDate } from '../../components/GenderAndBirthDate';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import GuestLayout from '../../layouts/GuestLayout';
import { useT } from '../../lib/i18n';

export default function Register({ passwordPolicy }: { passwordPolicy: PasswordPolicy }) {
    const t = useT();
    const form = useForm({
        first_name: '',
        last_name: '',
        email: '',
        password: '',
        password_confirmation: '',
        birth_date: '',
        gender: '',
    });

    return (
        <GuestLayout title={t('auth.create_account')}>
            <h1 className="text-xl font-bold">{t('auth.create_account')}</h1>
            <form
                onSubmit={(event) => {
                    event.preventDefault();
                    form.post('/register', {
                        onSuccess: () => clearSecrets(form, 'password', 'password_confirmation'),
                        onError: () => clearSecrets(form, 'password', 'password_confirmation'),
                    });
                }}
                className="form-stack"
                noValidate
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
                <Field
                    label={t('field.email')}
                    name="email"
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
                <GenderAndBirthDate
                    birthDate={form.data.birth_date}
                    gender={form.data.gender}
                    errors={form.errors}
                    onBirthDate={(value) => form.setData('birth_date', value)}
                    onGender={(value) => form.setData('gender', value)}
                />
                <Button variant="success" disabled={form.processing} className="w-full">
                    {t('auth.register')}
                </Button>
            </form>
            <p className="text-center">
                <Link href="/login" className="link">
                    {t('auth.have_account')}
                </Link>
            </p>
        </GuestLayout>
    );
}
