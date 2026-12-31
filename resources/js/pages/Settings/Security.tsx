import { Link, useForm, usePage } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { ChangeHistory, type Changes } from '../../components/ChangeHistory';
import type { FilterValues } from '../../components/FilterPanel';
import { ContactsCard, type Contact } from '../../components/ContactsCard';
import { EmailCard, type PendingChange } from '../../components/EmailCard';
import { FormCard } from '../../components/Form';
import { PasswordField, clearSecrets, type PasswordPolicy } from '../../components/PasswordField';
import { Button } from '../../components/ui';
import { When } from '../../components/When';
import { useT, type Key } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';
import { useHydrated } from '../../lib/hydrated';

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
    agreements: Agreement[];
    passwordPolicy: PasswordPolicy | null;
    passwordChangedAt: string | null;
    notices: Notice[];
    change: PendingChange | null;
    frozenUntil: string | null;
    contacts: Contact[] | null;
    emailVerifiedAt: string | null;
    history: Changes;
    filters: FilterValues;
}

interface Agreement {
    id: number;
    document: 'terms' | 'privacy' | 'newsletter';
    version: string;
    locale: string | null;
    acceptedAt: string;
}

function Agreements({ agreements }: { agreements: Agreement[] }) {
    const t = useT();
    if (agreements.length === 0) return null;

    return (
        <section className="panel card-body" aria-labelledby="agreements">
            <h2 id="agreements" className="title-card label-icon">
                <AppIcon name="terms" />
                {t('settings.agreements')}
            </h2>
            <ul className="stack">
                {agreements.map(({ id, document, version, locale, acceptedAt }) => (
                    <li key={id}>
                        {document === 'newsletter' ? (
                            t('settings.agreement_news')
                        ) : (
                            <Link href={`/${document}?revision=${version}&locale=${locale ?? 'en'}`} className="link">
                                <AppIcon name={document} />
                                {t('settings.agreement_item', { document: t(`document.${document}`), version })}
                            </Link>
                        )}
                        <p className="muted">{acceptedAt.slice(0, 10)}</p>
                    </li>
                ))}
            </ul>
        </section>
    );
}

export default function Security({
    agreements,
    passwordPolicy,
    passwordChangedAt,
    notices,
    change,
    frozenUntil,
    contacts,
    emailVerifiedAt,
    history,
    filters,
}: Props) {
    const t = useT();
    const hydrated = useHydrated();
    const user = usePage().props.user!;
    // No password is sent anywhere before the form is.
    const password = useForm({
        current_password: '',
        password: '',
        password_confirmation: '',
    });
    password.transform((data) => ({ ...data, policy_version: passwordPolicy?.version }));

    return (
        <>
            {frozenUntil && (
                <p className="card-body label-icon" role="status">
                    <AppIcon name="lock" />
                    <When text="credentials.frozen_notice" at={frozenUntil} time />
                </p>
            )}

            <EmailCard change={change} verifiedAt={emailVerifiedAt} />

            {contacts && <ContactsCard contacts={contacts} />}

            <ChangeHistory history={history} filters={filters} />

            <Agreements agreements={agreements} />

            <FormCard
                title={t('settings.change_password')}
                action="/settings/password"
                onSubmit={() => {
                    password.put('/settings/password', {
                        preserveScroll: true,
                        onSuccess: () =>
                            clearSecrets(password, 'current_password', 'password', 'password_confirmation'),
                        // Only what was refused is emptied, so that the rest need not be typed again.
                        onError: (errors) => {
                            if (errors.current_password) clearSecrets(password, 'current_password');
                            if (errors.password) clearSecrets(password, 'password', 'password_confirmation');
                            else if (errors.password_confirmation) clearSecrets(password, 'password_confirmation');
                        },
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
                    onChange={(value) => {
                        password.setData('current_password', value);
                        password.clearErrors('current_password');
                    }}
                    error={password.errors.current_password}
                />
                <PasswordField
                    label={t('field.new_password')}
                    name="password"
                    autoComplete="new-password"
                    required
                    policy={passwordPolicy}
                    login={[user.email, user.handle ?? '']}
                    checking={password.processing}
                    value={password.data.password}
                    onChange={(value) => {
                        password.setData('password', value);
                        password.clearErrors('password', 'password_confirmation');
                    }}
                    error={password.errors.password}
                />
                <PasswordField
                    label={t('field.password_confirmation')}
                    name="password_confirmation"
                    autoComplete="new-password"
                    required
                    repeats={password.data.password}
                    limit={passwordPolicy?.maxLength}
                    value={password.data.password_confirmation}
                    onChange={(value) => {
                        password.setData('password_confirmation', value);
                        password.clearErrors('password_confirmation');
                    }}
                    error={password.errors.password_confirmation}
                />
                <Button icon="save" busy={password.processing} disabled={!hydrated}>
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
