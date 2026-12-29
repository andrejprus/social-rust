import { useId, type KeyboardEvent, type ReactNode } from 'react';

import { AppIcon, type IconName } from './AppIcon';

/** Tabs with their panel; the arrows move between tabs and open them. */
export function Tabs<Id extends string>({
    label,
    tabs,
    value,
    onChange,
    className = '',
    children,
}: {
    label: string;
    tabs: { id: Id; label: string; icon: IconName }[];
    value: Id;
    onChange: (id: Id) => void;
    className?: string;
    children: ReactNode;
}) {
    const id = useId();

    const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
        const at = tabs.findIndex((tab) => tab.id === value);
        const next: Record<string, number> = {
            ArrowRight: (at + 1) % tabs.length,
            ArrowLeft: (at - 1 + tabs.length) % tabs.length,
            Home: 0,
            End: tabs.length - 1,
        };

        if (!(event.key in next)) return;

        event.preventDefault();
        onChange(tabs[next[event.key]].id);
        (event.currentTarget.children[next[event.key]] as HTMLElement).focus();
    };

    return (
        <>
            <div role="tablist" aria-label={label} className={`tabs ${className}`} onKeyDown={onKeyDown}>
                {tabs.map((tab) => (
                    <button
                        key={tab.id}
                        type="button"
                        role="tab"
                        id={`${id}-${tab.id}`}
                        aria-selected={value === tab.id}
                        aria-controls={`${id}-panel`}
                        tabIndex={value === tab.id ? 0 : -1}
                        onClick={() => onChange(tab.id)}
                        className="tabs-tab"
                    >
                        <AppIcon name={tab.icon} />
                        {tab.label}
                    </button>
                ))}
            </div>
            <div role="tabpanel" id={`${id}-panel`} aria-labelledby={`${id}-${value}`} tabIndex={0}>
                {children}
            </div>
        </>
    );
}
