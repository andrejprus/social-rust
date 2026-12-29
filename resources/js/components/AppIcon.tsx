import {
    IconArrowBigUp,
    IconCheck,
    IconChevronLeft,
    IconCircle,
    IconEye,
    IconEyeOff,
    IconKey,
    IconMail,
    IconMailForward,
    IconSend,
    IconX,
} from '@tabler/icons-react';

const registry = {
    'arrow-left': IconChevronLeft,
    mail: IconMail,
    'mail-forward': IconMailForward,
    send: IconSend,
    'caps-lock': IconArrowBigUp,
    done: IconCheck,
    hide: IconEyeOff,
    key: IconKey,
    pending: IconCircle,
    reveal: IconEye,
    x: IconX,
};

export type AppIconName = keyof typeof registry;

/** Decorative: whatever uses it gives the visible label or accessible name. */
export function AppIcon({ name, className = '' }: { name: AppIconName; className?: string }) {
    const Glyph = registry[name];

    return <Glyph aria-hidden="true" focusable="false" className={`app-icon ${className}`} />;
}
