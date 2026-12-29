import { useEffect, useId, useRef, useState } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon } from './AppIcon';
import { ClearButton, errorId, FieldShell } from './FieldShell';
import { Button } from './ui';

/** One file, with a preview for images and a check of type and size before anything is sent. */
export function FilePicker({
    label,
    name,
    accept,
    maxBytes,
    hint,
    value,
    onChange,
    error,
    preview = false,
}: {
    label: string;
    name?: string;
    accept?: string;
    maxBytes?: number;
    hint?: string;
    value: File | null;
    onChange: (file: File | null) => void;
    error?: string;
    preview?: boolean;
}) {
    const t = useT();
    const id = useId();
    const input = useRef<HTMLInputElement>(null);
    const button = useRef<HTMLButtonElement>(null);
    const [refused, setRefused] = useState<string>();
    const [url, setUrl] = useState<string>();
    const message = refused ?? error;

    useEffect(() => {
        if (!value && input.current) input.current.value = '';
        if (!value || !preview || !URL.createObjectURL) return setUrl(undefined);

        const next = URL.createObjectURL(value);
        setUrl(next);

        return () => URL.revokeObjectURL(next);
    }, [value, preview]);

    const choose = (file: File | null) => {
        const types = accept?.split(',').map((type) => type.trim());
        const reason = !file
            ? undefined
            : types && !types.includes(file.type)
              ? t('file.type')
              : maxBytes && file.size > maxBytes
                ? t('file.size', { size: Math.round(maxBytes / 1024 / 1024) })
                : undefined;

        setRefused(reason);
        onChange(reason ? null : file);
    };

    return (
        <FieldShell id={id} label={label} error={message}>
            <div className="file">
                <input
                    ref={input}
                    name={name}
                    type="file"
                    accept={accept}
                    className="sr-only"
                    tabIndex={-1}
                    aria-hidden="true"
                    onChange={(event) => choose(event.target.files?.[0] ?? null)}
                />
                {url && <img src={url} alt="" className="avatar avatar-large" />}
                <Button
                    ref={button}
                    id={id}
                    type="button"
                    variant="secondary"
                    icon="photo"
                    aria-labelledby={`${id}-label ${id}-choose`}
                    aria-describedby={message ? errorId(id) : undefined}
                    onClick={() => input.current?.click()}
                >
                    <span id={`${id}-choose`}>{t('file.choose')}</span>
                </Button>
                <span className="muted min-w-0 flex-1 basis-32 wrap-anywhere">{value?.name ?? t('file.none')}</span>
                {value && (
                    <ClearButton
                        label={label}
                        onClick={() => {
                            if (input.current) input.current.value = '';
                            choose(null);
                            button.current?.focus();
                        }}
                    />
                )}
            </div>
            {hint && (
                <p className="muted mt-1">
                    <AppIcon name="about" /> {hint}
                </p>
            )}
        </FieldShell>
    );
}
