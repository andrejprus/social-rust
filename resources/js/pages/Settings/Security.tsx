import { useForm, usePage } from '@inertiajs/react';

import { FormCard } from '../../components/Form';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';

export default function Security({ passwordPolicy }: { passwordPolicy: PasswordPolicy }) {
    const t = useT();
    const user = usePage().props.user!;
    const email = useForm({ email: user.email });
    const password = useForm({ current_password: '', password: '', password_confirmation: '' });
    const sessions = useForm({ password: '' });

    return (
        <>
            <FormCard
                title={t('settings.change_email')}
                onSubmit={() => {
                    email.put('/settings/email', { preserveScroll: true });
                }}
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
                <Button icon="save" busy={email.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <FormCard
                title={t('settings.change_password')}
                onSubmit={() => {
                    password.put('/settings/password', {
                        preserveScroll: true,
                        onSuccess: () =>
                            clearSecrets(password, 'current_password', 'password', 'password_confirmation'),
                        onError: () => clearSecrets(password, 'password', 'password_confirmation'),
                    });
                }}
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
                    login={[user.email, user.name]}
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
                <Button icon="save" busy={password.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>

            <FormCard
                title={t('settings.other_sessions')}
                intro={<p className="muted">{t('settings.other_sessions_text')}</p>}
                onSubmit={() => {
                    sessions.delete('/settings/sessions', {
                        preserveScroll: true,
                        onFinish: () => clearSecrets(sessions, 'password'),
                    });
                }}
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
                <Button icon="logout" variant="secondary" busy={sessions.processing}>
                    {t('settings.log_out_others')}
                </Button>
            </FormCard>
        </>
    );
}

Security.layout = inSettings((_, t) => t('settings.security'));
