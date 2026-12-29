import { useEffect, useId, useRef, useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { ClearButton, errorId, FieldShell } from '../FieldShell';
import { overflowAt } from './text';

/**
 * The field for the main thought. A copy of the text lies under it: it makes the field as tall
 * as what is written, marks what is over the limit and shows where the caret is, so that it
 * can be kept above an on-screen keyboard.
 */
export function PostText({
    value,
    onChange,
    max,
    error,
    describedBy,
    inputRef,
}: {
    value: string;
    onChange: (value: string) => void;
    max: number;
    error?: string;
    describedBy?: string;
    inputRef: React.RefObject<HTMLTextAreaElement | null>;
}) {
    const t = useT();
    const id = useId();
    const marker = useRef<HTMLSpanElement>(null);
    const [caret, setCaret] = useState(0);
    const over = overflowAt(value, max);

    const follow = () => {
        if (document.activeElement === inputRef.current) marker.current?.scrollIntoView?.({ block: 'nearest' });
    };
    useEffect(follow, [caret, value]);
    useEffect(() => {
        // The keyboard shrinks the visible part of the page without changing the layout.
        const viewport = window.visualViewport;
        viewport?.addEventListener('resize', follow);

        return () => viewport?.removeEventListener('resize', follow);
    });

    // The copy in pieces: cut at the caret and where the limit is passed.
    const cuts = [...new Set([0, Math.min(caret, value.length), over ?? value.length, value.length])].sort(
        (a, b) => a - b,
    );
    const pieces = cuts.slice(0, -1).map((start, index) => ({ start, text: value.slice(start, cuts[index + 1]) }));

    return (
        <FieldShell id={id} label={t('posts.text')} error={error}>
            <div className="control control-area">
                <AppIcon name="edit" className="control-icon" />
                <div className="grow-field">
                    <div aria-hidden="true" className="grow-mirror">
                        {pieces.map(({ start, text }) => (
                            <span key={start}>
                                {start === caret && <span ref={marker} />}
                                {over !== null && start >= over ? <mark>{text}</mark> : text}
                            </span>
                        ))}
                        {caret >= value.length && <span ref={marker} />}
                        {'\u200b'}
                    </div>
                    <textarea
                        ref={inputRef}
                        id={id}
                        name="text"
                        rows={3}
                        className="input"
                        value={value}
                        aria-invalid={error || over !== null ? true : undefined}
                        aria-describedby={[error ? errorId(id) : '', describedBy ?? ''].join(' ').trim() || undefined}
                        onChange={(event) => {
                            onChange(event.target.value);
                            setCaret(event.target.selectionStart);
                        }}
                        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
                    />
                </div>
                {value !== '' && (
                    <ClearButton
                        label={t('posts.text')}
                        onClick={() => {
                            onChange('');
                            setCaret(0);
                            inputRef.current?.focus();
                        }}
                    />
                )}
            </div>
        </FieldShell>
    );
}
