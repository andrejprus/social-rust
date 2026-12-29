import { useForm, usePage } from '@inertiajs/react';

import { Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

export default function Security() {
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
                            onSuccess: () => password.reset(),
                            onError: () => password.reset('password', 'password_confirmation'),
                        });
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('field.current_password')}
                        name="current_password"
                        icon="lock"
                        type="password"
                        autoComplete="current-password"
                        required
                        value={password.data.current_password}
                        onChange={(event) => password.setData('current_password', event.target.value)}
                        error={password.errors.current_password}
                    />
                    <Field
                        label={t('field.new_password')}
                        name="password"
                        icon="password"
                        type="password"
                        autoComplete="new-password"
                        required
                        value={password.data.password}
                        onChange={(event) => password.setData('password', event.target.value)}
                        error={password.errors.password}
                    />
                    <Field
                        label={t('field.password_confirmation')}
                        name="password_confirmation"
                        icon="password"
                        type="password"
                        autoComplete="new-password"
                        required
                        value={password.data.password_confirmation}
                        onChange={(event) => password.setData('password_confirmation', event.target.value)}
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
                            onFinish: () => sessions.reset(),
                        });
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('field.password')}
                        name="sessions_password"
                        icon="lock"
                        type="password"
                        autoComplete="current-password"
                        required
                        value={sessions.data.password}
                        onChange={(event) => sessions.setData('password', event.target.value)}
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
