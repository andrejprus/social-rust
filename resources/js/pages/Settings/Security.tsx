import { useForm, usePage } from '@inertiajs/react';

import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function Security({ passwordPolicy }: { passwordPolicy: PasswordPolicy }) {
    const t = useT();
    const user = usePage().props.user!;
    const email = useForm({ email: user.email });
    const password = useForm({ current_password: '', password: '', password_confirmation: '' });
    const sessions = useForm({ password: '' });

    return (
        <SettingsLayout title={t('settings.security')}>
            <section className="card-body">
                <h2 className="title-card">{t('settings.change_email')}</h2>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        email.put('/settings/email', { preserveScroll: true });
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('field.email')}
                        name="email"
                        icon="mail"
                        type="email"
                        autoComplete="email"
                        required
                        value={email.data.email}
                        onChange={(event) => email.setData('email', event.target.value)}
                        error={email.errors.email}
                    />
                    <p className="muted">{t('settings.change_email_hint')}</p>
                    <Button icon="save" disabled={email.processing}>
                        {t('common.save')}
                    </Button>
                </form>
            </section>

            <section className="card-body">
                <h2 className="title-card">{t('settings.change_password')}</h2>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        password.put('/settings/password', {
                            preserveScroll: true,
                            onSuccess: () =>
                                clearSecrets(password, 'current_password', 'password', 'password_confirmation'),
                            onError: () => clearSecrets(password, 'password', 'password_confirmation'),
                        });
                    }}
                    className="form-stack"
                >
                    <PasswordField
                        label={t('field.current_password')}
                        name="current_password"
                        autoComplete="current-password"
                        required
                        value={password.data.current_password}
                        onChange={(value) => password.setData('current_password', value)}
                        error={password.errors.current_password}
                    />
                    <PasswordField
                        label={t('field.new_password')}
                        name="password"
                        autoComplete="new-password"
                        required
                        policy={passwordPolicy}
                        login={user.email}
                        value={password.data.password}
                        onChange={(value) => password.setData('password', value)}
                        error={password.errors.password}
                    />
                    <PasswordField
                        label={t('field.password_confirmation')}
                        name="password_confirmation"
                        autoComplete="new-password"
                        required
                        repeats={password.data.password}
                        value={password.data.password_confirmation}
                        onChange={(value) => password.setData('password_confirmation', value)}
                        error={password.errors.password_confirmation}
                    />
                    <Button icon="save" disabled={password.processing}>
                        {t('common.save')}
                    </Button>
                </form>
            </section>

            <section className="card-body">
                <h2 className="font-semibold">{t('settings.other_sessions')}</h2>
                <p className="muted mb-3">{t('settings.other_sessions_text')}</p>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        sessions.delete('/settings/sessions', {
                            preserveScroll: true,
                            onFinish: () => clearSecrets(sessions, 'password'),
                        });
                    }}
                    className="form-stack"
                >
                    <PasswordField
                        label={t('field.password')}
                        name="sessions_password"
                        autoComplete="current-password"
                        required
                        value={sessions.data.password}
                        onChange={(value) => sessions.setData('password', value)}
                        error={sessions.errors.password}
                    />
                    <Button icon="logout" variant="secondary" disabled={sessions.processing}>
                        {t('settings.log_out_others')}
                    </Button>
                </form>
            </section>
        </SettingsLayout>
    );
}
