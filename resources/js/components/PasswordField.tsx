import { router, usePage } from '@inertiajs/react';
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
import { holdSecret } from '../lib/secrets';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { Spinner } from './Loading';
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
    /** Wrong, with the reason said elsewhere. */
    invalid?: boolean;
    hideLabel?: boolean;
    /** Shows the requirements of a new password; `null` where the server has none in force. */
    policy?: PasswordPolicy | null;
    /** What a new password must differ from whole: the address and, for an account, the handle. */
    login?: string | string[];
    /** The account has a name the page was not told, so only the server can pass that rule. */
    loginPartly?: boolean;
    /** The longest a repeat may be: that of the password it repeats. */
    limit?: number;
    /** The form is being sent, and the server is checking what only it can. */
    checking?: boolean;
    /** The password a confirmation must repeat. */
    repeats?: string;
    /** The person moved on from the field. */
    onBlur?: () => void;
};

/** A note with nothing to say takes no room, and stays where a reader can hear what appears in it. */
function lengthClass(note: string, tooLong: boolean) {
    if (note === '') return 'sr-only';

    return tooLong ? 'field-error' : 'muted';
}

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
    invalid = false,
    error,
    hideLabel = false,
    policy,
    login = '',
    loginPartly = false,
    limit,
    checking = false,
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
    const seconds = usePage().props.passwordReveal ?? 10;

    useEffect(() => {
        latest.current = { value, onChange };
    });

    if (revealed && value === '') setRevealed(false);
    // An emptied field starts over: nothing was left or sent with what is typed next.
    if (value === '' && (left || submitted)) {
        setLeft(false);
        setSubmitted(false);
    }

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
        const release =
            form &&
            holdSecret(form, () => {
                const now = ref.current?.value;

                return now !== undefined && now !== latest.current.value ? () => latest.current.onChange(now) : null;
            });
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
        form?.addEventListener('submit', sending);
        window.addEventListener('pagehide', empty);
        window.addEventListener('pageshow', restored);
        window.addEventListener('blur', forget);
        document.addEventListener('visibilitychange', forget);

        return () => {
            release?.();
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
    const longest = policy?.maxLength ?? limit;
    const tooLong = longest !== undefined && length > longest;
    const mismatch =
        repeats !== undefined && repeats !== '' && value !== '' && value !== repeats && (left || submitted);
    const rules = policy
        ? [
              {
                  // The plural follows the first number, the upper one.
                  text: t('password.rule_length', { max: policy.maxLength, min: policy.minLength }),
                  met: length >= policy.minLength && !tooLong,
                  partly: false,
              },
              { text: t('password.rule_login'), met: !sameAsAny(judged, login), partly: loginPartly },
          ]
        : [];
    let lengthNote = '';
    if (tooLong) lengthNote = t('password.over_limit');
    else if (policy && length === longest) lengthNote = t('password.limit_reached');
    else if (policy && judged !== judged.trim()) lengthNote = t('password.edge_spaces');
    // The page drops the server's message once the value is edited.
    const message = error ?? (mismatch ? t('password_confirmation.mismatch') : undefined);
    const described = [
        message && `${id}-error`,
        policy && `${id}-rules`,
        capsLock && `${id}-caps`,
        tooLong && `${id}-length`,
    ]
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
                        {rules.map(({ text, met, partly }) => {
                            const state = value === '' || (met && partly) ? 'idle' : met ? 'met' : 'unmet';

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
                        <li data-state={checking ? 'checking' : 'idle'}>
                            {checking ? <Spinner /> : <AppIcon name="pending" size="sm" />}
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
            <div
                className="control password-control"
                // Leaving the field and its buttons together is leaving it.
                onBlur={(event) => {
                    if (value !== '' && !event.currentTarget.contains(event.relatedTarget)) setLeft(true);
                }}
            >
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
                    aria-invalid={message || tooLong || invalid ? true : undefined}
                    // The form is not sent while this is set.
                    data-blocked={tooLong || undefined}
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
                        onMouseDown={(event) => event.preventDefault()}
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
                    onMouseDown={(event) => event.preventDefault()}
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
            {longest !== undefined && (
                <>
                    {policy && judged !== '' && (
                        <p className="muted">{t('password.used', { used: length, max: policy.maxLength })}</p>
                    )}
                    {/* Kept on the page, empty, so that what appears in it is announced. */}
                    <p id={`${id}-length`} role="status" className={lengthClass(lengthNote, tooLong)}>
                        {lengthNote}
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
