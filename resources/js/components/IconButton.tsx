import type { ButtonHTMLAttributes, ReactNode, Ref } from 'react';

import { useLatched } from '../lib/loading';
import { AppIcon, type IconName, type IconSize } from './AppIcon';
import { ThemeIcon } from './icons';
import { Spinner } from './Loading';
import { Tooltip } from './Tooltip';

/**
 * A button that is only an icon. Its label is the accessible name and the hint shown on hover
 * and keyboard focus. While `busy` the spinner stands where the icon was, so the size stays.
 */
export function IconButton({
    icon,
    label,
    hint,
    size,
    busy = false,
    disabled,
    align = 'center',
    side,
    className = 'control-button',
    children,
    ...props
}: Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'aria-label'> & {
    /** `theme` is the icon that follows the colour theme. */
    icon: IconName | 'theme';
    label: string;
    /** More than the name says, shown in its place as the hint. */
    hint?: string;
    size?: IconSize;
    busy?: boolean;
    /** Where the hint hangs, so that it stays on the screen. */
    align?: 'center' | 'start' | 'end';
    side?: 'top' | 'bottom';
    ref?: Ref<HTMLButtonElement>;
    /** Extra marks on the button, such as a count. */
    children?: ReactNode;
}) {
    const spinning = useLatched(busy);

    return (
        <Tooltip text={hint ?? label} align={align} side={side}>
            <button
                type="button"
                className={className}
                aria-label={label}
                aria-description={hint}
                aria-busy={busy || undefined}
                disabled={disabled || busy}
                {...props}
            >
                {spinning ? <Spinner /> : icon === 'theme' ? <ThemeIcon /> : <AppIcon name={icon} size={size} />}
                {children}
            </button>
        </Tooltip>
    );
}
