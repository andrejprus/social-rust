import { useEffect, useId, useRef, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';
import { Button } from './ui';

interface Props {
    open: boolean;
    title: string;
    icon?: IconName;
    onClose: () => void;
    children: ReactNode;
}

/** A modal dialog. The native element underneath traps the focus and blocks the page. */
export function Dialog({ open, ...props }: Props) {
    return open ? <Modal {...props} /> : null;
}

function Modal({ title, icon = 'about', onClose, children }: Omit<Props, 'open'>) {
    const t = useT();
    const id = useId();
    const dialog = useRef<HTMLDialogElement>(null);

    useEffect(() => {
        const element = dialog.current!;
        const before = document.activeElement as HTMLElement | null;
        element.showModal();
        element.querySelector<HTMLElement>('[data-initial-focus]')?.focus();

        return () => {
            element.close();
            before?.focus();
        };
    }, []);

    return (
        <dialog
            ref={dialog}
            className="dialog"
            aria-labelledby={id}
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
            // The browser may close it on its own, for example on a second Escape.
            onClose={(event) => {
                if (!event.currentTarget.open) onClose();
            }}
            onClick={(event) => {
                if (event.target === event.currentTarget) onClose();
            }}
        >
            <div className="dialog-body">
                <div className="flex items-center gap-2">
                    <AppIcon name={icon} />
                    <h2 id={id} className="flex-1 text-lg font-semibold">
                        {title}
                    </h2>
                    <button type="button" className="control-button" aria-label={t('dialog.close')} onClick={onClose}>
                        <AppIcon name="clear" />
                    </button>
                </div>
                {children}
            </div>
        </dialog>
    );
}

/** The question before something that cannot be taken back. Cancel gets the focus. */
export function ConfirmDialog({
    open,
    title,
    text,
    confirmLabel,
    icon = 'error',
    variant = 'danger',
    busy = false,
    onConfirm,
    onClose,
}: {
    open: boolean;
    title: string;
    text: string;
    confirmLabel: string;
    icon?: IconName;
    /** `primary` for a step that is weighty but deletes nothing. */
    variant?: 'danger' | 'primary';
    busy?: boolean;
    onConfirm: () => void;
    onClose: () => void;
}) {
    const t = useT();

    return (
        <Dialog open={open} title={title} icon={icon} onClose={onClose}>
            <p className="muted">{text}</p>
            <div className="flex flex-wrap justify-end gap-2">
                <Button type="button" variant="secondary" icon="clear" data-initial-focus onClick={onClose}>
                    {t('common.cancel')}
                </Button>
                <Button type="button" variant={variant} icon={icon} busy={busy} onClick={onConfirm}>
                    {confirmLabel}
                </Button>
            </div>
        </Dialog>
    );
}
