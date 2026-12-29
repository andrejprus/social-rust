import { cloneElement, useId, useState, type ReactElement } from 'react';

/**
 * A hint shown on hover and on keyboard focus. The control keeps its own accessible name;
 * `describe` also reads the hint as its description, for hints that say more than the name.
 */
export function Tooltip({
    text,
    describe = false,
    align = 'center',
    side = 'bottom',
    className = '',
    children,
}: {
    text: string;
    describe?: boolean;
    align?: 'center' | 'start' | 'end';
    /** `top` where there is no room below, such as at the lower edge of the screen. */
    side?: 'top' | 'bottom';
    className?: string;
    children: ReactElement<{ 'aria-describedby'?: string }>;
}) {
    const id = useId();
    const [dismissed, setDismissed] = useState(false);

    return (
        <span
            className={`tooltip-anchor ${className}`}
            data-dismissed={dismissed || undefined}
            onKeyDown={(event) => event.key === 'Escape' && setDismissed(true)}
            onPointerLeave={() => setDismissed(false)}
            onBlur={() => setDismissed(false)}
        >
            {describe ? cloneElement(children, { 'aria-describedby': id }) : children}
            <span role="tooltip" id={id} className={`tooltip tooltip-${align} ${side === 'top' ? 'tooltip-top' : ''}`}>
                {text}
            </span>
        </span>
    );
}
