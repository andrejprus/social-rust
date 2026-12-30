import { Link, useForm, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { FormCard } from '../../components/Form';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button, Field } from '../../components/ui';
import { When } from '../../components/When';
import { useT, type Key } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';

export interface Notice {
    id: number;
    kind: string;
    device: string | null;
    at: string;
}

/** What the owner was told about, newest first. */
function Notices({ notices }: { notices: Notice[] }) {
    const t = useT();

    return (
        <section className="card-body space-y-3" aria-labelledby="security-notices">
            <h2 id="security-notices" className="title-card">
                {t('security.notices')}
            </h2>
            {notices.length === 0 ? (
                <p className="muted">{t('security.none')}</p>
            ) : (
                <ul className="space-y-3">
                    {notices.map((notice) => (
                        <li key={notice.id}>
                            <p className="label-icon">
                                <AppIcon name="shield" />
                                {t(`security.notice.${notice.kind}` as Key)}
                            </p>
                            <p className="muted break-words">
                                <When text="security.on" at={notice.at} time />
                                {notice.device && ` · ${notice.device}`}
                            </p>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}

interface Props {
    passwordPolicy: PasswordPolicy;
    passwordChangedAt: string | null;
    notices: Notice[];
}

export default function Security({ passwordPolicy, passwordChangedAt, notices }: Props) {
    const t = useT();
    const user = usePage().props.user!;
    const email = useForm({ email: user.email });
    const password = useForm({ current_password: '', password: '', password_confirmation: '' });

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
                <p className="muted">
                    {passwordChangedAt ? (
                        <When text="settings.password_changed_on" at={passwordChangedAt} />
                    ) : (
                        t('settings.password_change_unrecorded')
                    )}
                </p>
                <p className="muted">{t('settings.password_signs_out')}</p>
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

            <p>
                <Link href="/settings/sessions" className="link label-icon">
                    <AppIcon name="devices" />
                    {t('session.manage')}
                </Link>
            </p>

            <Notices notices={notices} />
        </>
    );
}

Security.layout = inSettings((_, t) => t('settings.security'));
