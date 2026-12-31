import { Link, router, useForm } from '@inertiajs/react';
import { useEffect, useId, useLayoutEffect, useRef } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { Form } from '../../components/Form';
import { LoginPause, usePause, type Pause } from '../../components/LoginPause';
import { PasswordField, clearSecrets } from '../../components/PasswordField';
import { Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useDesktopFocus } from '../../lib/focus';
import { useT } from '../../lib/i18n';
import { holdSecret } from '../../lib/secrets';
import { inGuest } from '../../layouts/frames';

/** What the fields of the form really hold, whether or not anyone said they changed. */
function typedInto(form: HTMLFormElement) {
    const field = (name: string) => form.elements.namedItem(name) as HTMLInputElement;

    return { email: field('email').value, password: field('password').value, remember: field('remember').checked };
}

interface Props {
    verifying?: string | null;
    rememberDays: number;
    /** What lets this copy of the form be sent once. */
    attempt: string;
    /** Set after too many sendings. */
    pause?: Pause | null;
}

export default function Login({ verifying, rememberDays, attempt, pause }: Props) {
    const t = useT();
    const action = useAction();
    const form = useForm({ email: '', password: '', remember: false });
    const formId = useId();
    const warningId = useId();
    const pauseId = useId();
    const left = usePause(pause);
    const remember = useRef<HTMLInputElement>(null);
    const latest = useRef(form);
    useDesktopFocus('email');
    // Said of the pair, so it is filed under a name no field has. A pause says it itself.
    const refusal = pause ? undefined : (form.errors as { credentials?: string }).credentials;
    const edited = (field: 'email' | 'password') => form.clearErrors(field, 'credentials' as typeof field);

    useEffect(() => {
        latest.current = form;
    });

    // A browser or password manager may have filled the form before the page came alive, or later
    // without saying so. What is on screen is what is sent.
    useLayoutEffect(() => {
        const element = document.getElementById(formId) as HTMLFormElement;
        const differs = (password: boolean) => {
            const typed = typedInto(element);
            const { data } = latest.current;

            return typed.email !== data.email ||
                typed.remember !== data.remember ||
                (password && typed.password !== data.password)
                ? typed
                : null;
        };
        const adopt = (typed: ReturnType<typeof typedInto>) => latest.current.setData(typed);
        const first = differs(true);
        if (first) adopt(first);

        // Later on the password field reads itself.
        return holdSecret(element, () => {
            const typed = differs(false);

            return typed
                ? () => latest.current.setData((data) => ({ ...data, ...typed, password: data.password }))
                : null;
        });
    }, [formId]);

    return (
        <>
            {verifying && (
                <div className="form-stack">
                    <p className="muted">{t('verify.sign_in_hint')}</p>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="clear"
                        busy={action.running !== null}
                        onClick={() => router.post('/email/verify/cancel', { flow: verifying }, action.track('cancel'))}
                    >
                        {t('common.cancel')}
                    </Button>
                </div>
            )}
            <Form
                id={formId}
                title={t('auth.login')}
                icon="login"
                level={1}
                intro={<p className="muted">{t('auth.login_intro')}</p>}
                action="/login"
                onSubmit={() => {
                    // Never by itself when the wait ends, and not before it does.
                    if (left > 0) return;
                    // Read at the moment of sending: each answer brings the form a new one.
                    form.transform((data) => ({ ...data, attempt }));
                    form.post('/login', { onFinish: () => clearSecrets(form, 'password') });
                }}
            >
                {refusal && <ErrorText>{refusal}</ErrorText>}
                {pause && <LoginPause key={pause.until} id={pauseId} left={left} />}
                <Field
                    label={t('field.login')}
                    hint={t('auth.login_hint')}
                    type="text"
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    name="email"
                    icon="at"
                    autoComplete="username"
                    required
                    value={form.data.email}
                    onChange={(event) => {
                        form.setData('email', event.target.value);
                        edited('email');
                    }}
                    error={form.errors.email}
                    invalid={refusal !== undefined}
                />
                <PasswordField
                    label={t('field.password')}
                    name="password"
                    autoComplete="current-password"
                    required
                    value={form.data.password}
                    onChange={(value) => {
                        form.setData('password', value);
                        edited('password');
                    }}
                    error={form.errors.password}
                    invalid={refusal !== undefined}
                />
                <div>
                    <Checkbox
                        ref={remember}
                        label={t('auth.remember')}
                        name="remember"
                        value="1"
                        icon="desktop"
                        checked={form.data.remember}
                        aria-describedby={form.data.remember ? warningId : undefined}
                        onChange={(event) => {
                            form.setData('remember', event.target.checked);
                            form.clearErrors('remember');
                        }}
                        error={form.errors.remember}
                    />
                    {/* Short, and apart from the text the box points to, so nothing is read twice. */}
                    <p role="status" className="sr-only">
                        {form.data.remember ? t('auth.remember_on') : ''}
                    </p>
                    {form.data.remember && (
                        <div className="alert-warning">
                            <div id={warningId}>
                                <p className="label-icon">
                                    <AppIcon name="error" />
                                    {t('auth.shared_computer', { days: rememberDays })}
                                </p>
                                <p className="muted">{t('auth.remember_password_note')}</p>
                            </div>
                            <Button
                                type="button"
                                variant="secondary"
                                icon="shield"
                                onClick={() => {
                                    // Focus moves first: the button is about to go.
                                    remember.current?.focus();
                                    form.setData('remember', false);
                                }}
                            >
                                {t('auth.remember_undo')}
                            </Button>
                        </div>
                    )}
                </div>
                <Button
                    icon="login"
                    busy={form.processing}
                    disabled={left > 0}
                    aria-describedby={left > 0 ? pauseId : undefined}
                    className="w-full"
                >
                    {t('auth.login')}
                </Button>
            </Form>
            <p className="text-center">
                <Link
                    href="/forgot-password"
                    className="link"
                    onClick={() => {
                        // Carried to the reset form without entering a URL.
                        // Only what is an address: a handle, or half of one, would have to be erased.
                        const email = form.data.email.trim();
                        if (/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) sessionStorage.setItem('reset-email', email);
                    }}
                >
                    <AppIcon name="key" />
                    {t('auth.forgot_password')}
                </Link>
            </p>
            <hr className="divider" />
            <div className="space-y-2 text-center">
                <p className="muted">{t('auth.new_here')}</p>
                <Link href="/register" className={`${buttonClass('secondary')} w-full`}>
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </Link>
            </div>
        </>
    );
}

Login.layout = inGuest((_, t) => ({ title: t('auth.login') }));
