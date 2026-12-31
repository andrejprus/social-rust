import { useEffect, useId, useRef, useState, type InputHTMLAttributes, type KeyboardEvent } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { ErrorText } from './ui';

/** Sent by the server, which decides; this only mirrors it while typing. */
export interface PasswordPolicy {
    version: string;
    minLength: number;
    maxLength: number;
    maxBytes: number;
    revealSeconds: number;
}

type Props = Pick<InputHTMLAttributes<HTMLInputElement>, 'name' | 'required' | 'autoFocus'> & {
    label: string;
    value: string;
    onChange: (value: string) => void;
    autoComplete: 'new-password' | 'current-password';
    error?: string;
    hideLabel?: boolean;
    /** Shows the requirements of a new password; `null` where the server has none in force. */
    policy?: PasswordPolicy | null;
    /** What a new password must differ from whole: the address and, for an account, the handle. */
    login?: string | string[];
    /** The password a confirmation must repeat. */
    repeats?: string;
    /** The person moved on from the field. */
    onBlur?: () => void;
};

/** In an address only the domain ignores case; a handle ignores it and may carry an `@`. */
const loginKey = (text: string) => {
    const bare = text.replace(/^@/, '');
    const at = bare.lastIndexOf('@');

    return at < 0 ? bare.toLowerCase() : text.slice(0, -(bare.length - at)) + bare.slice(at).toLowerCase();
};

const sameAsAny = (value: string, logins: string | string[]) =>
    [logins].flat().some((login) => login !== '' && loginKey(value) === loginKey(login));

export function PasswordField({
    label,
    value,
    onChange,
    error,
    hideLabel = false,
    policy,
    login = '',
    repeats,
    onBlur,
    ...input
}: Props) {
    const t = useT();
    const id = useId();
    const ref = useRef<HTMLInputElement>(null);
    const [revealed, setRevealed] = useState(false);
    const [capsLock, setCapsLock] = useState(false);
    const [left, setLeft] = useState(false);
    const seconds = policy?.revealSeconds ?? 30;

    if (revealed && value === '') setRevealed(false);

    useEffect(() => {
        if (!revealed) return;
        const hide = () => setRevealed(false);
        const hideUnseen = () => document.visibilityState === 'hidden' && hide();
        const form = ref.current?.form;
        const timer = window.setTimeout(hide, seconds * 1000);
        document.addEventListener('visibilitychange', hideUnseen);
        window.addEventListener('pagehide', hide);
        form?.addEventListener('submit', hide);

        return () => {
            window.clearTimeout(timer);
            document.removeEventListener('visibilitychange', hideUnseen);
            window.removeEventListener('pagehide', hide);
            form?.removeEventListener('submit', hide);
        };
    }, [revealed, seconds]);

    const readCapsLock = (event: KeyboardEvent<HTMLInputElement>) =>
        setCapsLock(event.getModifierState?.('CapsLock') ?? false);

    // Counted as the server counts: Unicode scalar values, not UTF-16 units.
    const length = Array.from(value).length;
    const tooLong = !!policy && length > policy.maxLength;
    const mismatch = repeats !== undefined && value !== '' && value !== repeats && left;
    const rules = policy
        ? [
              { text: t('password.rule_min', { min: policy.minLength }), met: length >= policy.minLength },
              { text: t('password.rule_max', { max: policy.maxLength }), met: !tooLong },
              { text: t('password.rule_login'), met: !sameAsAny(value, login) },
          ]
        : [];
    const message = error ?? (mismatch ? t('password.mismatch') : undefined);
    const described = [message && `${id}-error`, policy && `${id}-rules`].filter(Boolean).join(' ');

    return (
        <div>
            <label htmlFor={id} className={hideLabel ? 'sr-only' : 'label'}>
                {label}
            </label>
            <div className="control password-control">
                <AppIcon name="key" className="control-icon" />
                <input
                    {...input}
                    data-autofocus={input.autoFocus || undefined}
                    ref={ref}
                    id={id}
                    className="input"
                    type={revealed ? 'text' : 'password'}
                    placeholder={hideLabel ? label : undefined}
                    autoCapitalize="none"
                    autoCorrect="off"
                    spellCheck={false}
                    aria-invalid={message ? true : undefined}
                    aria-describedby={described || undefined}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                    onKeyDown={readCapsLock}
                    onKeyUp={readCapsLock}
                    onBlur={() => {
                        if (value !== '') setLeft(true);
                        setCapsLock(false);
                        onBlur?.();
                    }}
                />
                {value !== '' && (
                    <IconButton
                        icon="clear"
                        label={t('password.clear', { field: label })}
                        align="end"
                        className="control-button password-action"
                        onClick={() => {
                            onChange('');
                            ref.current?.focus();
                        }}
                    />
                )}
                <IconButton
                    icon={revealed ? 'hide' : 'reveal'}
                    label={`${t(revealed ? 'password.hide' : 'password.show')}: ${label}`}
                    align="end"
                    className="control-button password-action"
                    aria-controls={id}
                    onClick={() => setRevealed(!revealed && value !== '')}
                />
            </div>
            <p role="status" className="password-caps">
                {capsLock && (
                    <>
                        <AppIcon name="caps-lock" />
                        {t('password.caps_lock')}
                    </>
                )}
            </p>
            <div id={`${id}-error`}>
                <ErrorText>{message}</ErrorText>
            </div>
            {policy === null && <ErrorText>{t('password.policy_unavailable')}</ErrorText>}
            {policy && (
                <div id={`${id}-rules`} className="password-rules">
                    <p className="muted">{t('password.hint')}</p>
                    <ul aria-label={t('password.requirements')}>
                        {rules.map(({ text, met }) => {
                            const state = value === '' ? 'idle' : met ? 'met' : 'unmet';

                            return (
                                <li key={text} data-state={state}>
                                    <AppIcon name={state === 'met' ? 'done' : 'pending'} size="sm" />
                                    {state !== 'idle' && (
                                        <span className="sr-only">{t(met ? 'password.met' : 'password.unmet')} </span>
                                    )}
                                    {text}
                                </li>
                            );
                        })}
                        <li data-state="idle">
                            <AppIcon name="pending" size="sm" />
                            {t('password.rule_common')}
                        </li>
                    </ul>
                    <p className="muted">{t('password.used', { used: length, max: policy.maxLength })}</p>
                    <p role="status" className="field-error">
                        {tooLong ? t('password.over_limit') : ''}
                    </p>
                </div>
            )}
        </div>
    );
}

/**
 * Empties secret fields once a request is over. Inertia makes submitted data the new defaults
 * after success, so `reset()` could bring a password back.
 */
export function clearSecrets<Data extends Record<string, unknown>>(
    form: { setData: (change: (data: Data) => Data) => void; setDefaults: (values: Partial<Data>) => void },
    ...fields: (keyof Data & string)[]
) {
    const empty = Object.fromEntries(fields.map((field) => [field, ''])) as Partial<Data>;
    form.setData((data) => ({ ...data, ...empty }));
    form.setDefaults(empty);
}
