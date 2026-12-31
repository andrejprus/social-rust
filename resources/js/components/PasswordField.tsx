import { router } from '@inertiajs/react';
import {
    useEffect,
    useId,
    useRef,
    useState,
    type ClipboardEvent,
    type DragEvent,
    type InputHTMLAttributes,
    type KeyboardEvent,
} from 'react';

import { SESSION_ENDED } from '../lib/expired';
import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { Button, ErrorText } from './ui';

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

/** How long a shown password stays readable where no policy says otherwise. */
const REVEAL_SECONDS = 10;

/** Sent through a form when one of its fields shows its password, so that the others hide theirs. */
const REVEALED = 'password:revealed';

/** In an address only the domain ignores case; a handle ignores it and may carry an `@`. */
const loginKey = (text: string) => {
    const bare = text.replace(/^@/, '');
    const at = bare.lastIndexOf('@');

    return at < 0 ? bare.toLowerCase() : text.slice(0, -(bare.length - at)) + bare.slice(at).toLowerCase();
};

const sameAsAny = (value: string, logins: string | string[]) =>
    value === value.trim() && [logins].flat().some((login) => login !== '' && loginKey(value) === loginKey(login));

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
    const [submitted, setSubmitted] = useState(false);
    const [refusedLines, setRefusedLines] = useState(false);
    /** The value from before a composed character, which the rules keep judging until it is done. */
    const [composedFrom, setComposedFrom] = useState<string | null>(null);
    const [reloading, setReloading] = useState(false);
    const latest = useRef({ value, onChange });
    const seconds = policy?.revealSeconds ?? REVEAL_SECONDS;

    useEffect(() => {
        latest.current = { value, onChange };
    });

    if (revealed && value === '') setRevealed(false);

    useEffect(() => {
        if (!revealed) return;
        const hide = () => setRevealed(false);
        const hideUnseen = () => document.visibilityState === 'hidden' && hide();
        const hideForAnother = (event: Event) => (event as CustomEvent<string>).detail !== id && hide();
        const form = ref.current?.form;
        const timer = window.setTimeout(hide, seconds * 1000);
        document.addEventListener('visibilitychange', hideUnseen);
        window.addEventListener('pagehide', hide);
        form?.addEventListener('submit', hide);
        form?.addEventListener(REVEALED, hideForAnother);

        return () => {
            window.clearTimeout(timer);
            document.removeEventListener('visibilitychange', hideUnseen);
            window.removeEventListener('pagehide', hide);
            form?.removeEventListener('submit', hide);
            form?.removeEventListener(REVEALED, hideForAnother);
        };
    }, [id, revealed, seconds]);

    useEffect(() => {
        const field = ref.current;
        const form = field?.form;
        // Some password managers fill a field without saying so: it is read again before the form
        // can be sent.
        const read = () => {
            const now = ref.current?.value;
            if (now !== undefined && now !== latest.current.value) latest.current.onChange(now);
        };
        const sending = () => {
            setSubmitted(true);
            setRefusedLines(false);
        };
        // Nothing secret is left in a page that the browser may keep for going back to.
        const empty = () => {
            if (ref.current) ref.current.value = '';
            latest.current.onChange('');
        };
        const restored = (event: PageTransitionEvent) => event.persisted && empty();
        const forget = () => setCapsLock(false);
        // Nor in one left on screen after the session is over, for the next person to reveal.
        const ended = () => {
            empty();
            setRevealed(false);
        };
        window.addEventListener(SESSION_ENDED, ended);
        form?.addEventListener('pointerdown', read, true);
        form?.addEventListener('keydown', read, true);
        form?.addEventListener('submit', sending);
        window.addEventListener('pagehide', empty);
        window.addEventListener('pageshow', restored);
        window.addEventListener('blur', forget);
        document.addEventListener('visibilitychange', forget);

        return () => {
            form?.removeEventListener('pointerdown', read, true);
            form?.removeEventListener('keydown', read, true);
            form?.removeEventListener('submit', sending);
            window.removeEventListener('pagehide', empty);
            window.removeEventListener('pageshow', restored);
            window.removeEventListener(SESSION_ENDED, ended);
            window.removeEventListener('blur', forget);
            document.removeEventListener('visibilitychange', forget);
        };
    }, []);

    const readCapsLock = (event: KeyboardEvent<HTMLInputElement>) =>
        setCapsLock(event.getModifierState?.('CapsLock') ?? false);

    const change = (next: string) => {
        setRefusedLines(false);
        onChange(next);
    };

    // A password is one line, and the browser would quietly join what is pasted or dropped.
    const refuseLines = (text: string | undefined, event: ClipboardEvent | DragEvent) => {
        if (text && /[\r\n]/.test(text)) {
            event.preventDefault();
            setRefusedLines(true);
        }
    };

    const reveal = () => {
        const next = !revealed && value !== '' && document.visibilityState !== 'hidden';
        if (next) ref.current?.form?.dispatchEvent(new CustomEvent(REVEALED, { detail: id }));
        setRevealed(next);
    };

    // Counted as the server counts: Unicode scalar values, not UTF-16 units.
    const judged = composedFrom ?? value;
    const length = Array.from(judged).length;
    const tooLong = !!policy && length > policy.maxLength;
    const mismatch =
        repeats !== undefined && repeats !== '' && value !== '' && value !== repeats && (left || submitted);
    const rules = policy
        ? [
              {
                  // The plural follows the first number, the upper one.
                  text: t('password.rule_length', { max: policy.maxLength, min: policy.minLength }),
                  met: length >= policy.minLength && !tooLong,
              },
              { text: t('password.rule_login'), met: !sameAsAny(judged, login) },
          ]
        : [];
    // The page drops the server's message once the value is edited.
    const message = error ?? (mismatch ? t('password_confirmation.mismatch') : undefined);
    const described = [message && `${id}-error`, policy && `${id}-rules`, capsLock && `${id}-caps`]
        .filter(Boolean)
        .join(' ');

    return (
        <div>
            <label htmlFor={id} className={hideLabel ? 'sr-only' : 'label'}>
                {label}
            </label>
            {policy === null && (
                <div>
                    <ErrorText>{t('password.policy_unavailable')}</ErrorText>
                    <Button
                        type="button"
                        variant="link"
                        icon="refresh"
                        busy={reloading}
                        onClick={() =>
                            router.reload({ onStart: () => setReloading(true), onFinish: () => setReloading(false) })
                        }
                    >
                        {t('state.retry')}
                    </Button>
                </div>
            )}
            {policy && (
                <div id={`${id}-rules`} className="password-rules">
                    <p className="label-icon">
                        <AppIcon name="key" size="sm" />
                        {t('password.requirements')}
                    </p>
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
                    <p className="muted">{t('password.hint')}</p>
                    <p className="muted label-icon">
                        <AppIcon name="about" size="sm" />
                        {t('password.advice')}
                    </p>
                </div>
            )}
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
                    onChange={(event) => change(event.target.value)}
                    onPaste={(event) => refuseLines(event.clipboardData?.getData('text/plain'), event)}
                    onDrop={(event) => refuseLines(event.dataTransfer?.getData('text/plain'), event)}
                    onCompositionStart={() => setComposedFrom(value)}
                    onCompositionEnd={() => setComposedFrom(null)}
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
                            change('');
                            setRevealed(false);
                            ref.current?.focus();
                        }}
                    />
                )}
                <IconButton
                    icon={revealed ? 'hide' : 'reveal'}
                    label={`${t(revealed ? 'password.hide' : 'password.show')}: ${label}`}
                    hint={revealed ? undefined : t('password.show_for', { seconds })}
                    align="end"
                    className="control-button password-action"
                    aria-controls={id}
                    onClick={reveal}
                />
            </div>
            <p id={`${id}-caps`} role="status" className="password-caps">
                {capsLock && (
                    <>
                        <AppIcon name="caps-lock" />
                        {t('password.caps_lock')}
                    </>
                )}
            </p>
            <p role="status" className="muted">
                {refusedLines && t('password.invalid_format')}
            </p>
            <div id={`${id}-error`}>
                <ErrorText>{message}</ErrorText>
            </div>
            {policy && judged !== '' && (
                <>
                    <p className="muted">{t('password.used', { used: length, max: policy.maxLength })}</p>
                    <p role="status" className={tooLong ? 'field-error' : 'muted'}>
                        {tooLong
                            ? t('password.over_limit')
                            : length === policy.maxLength
                              ? t('password.limit_reached')
                              : judged !== judged.trim() && t('password.edge_spaces')}
                    </p>
                </>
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
