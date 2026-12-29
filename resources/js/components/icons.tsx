/** Names must also be listed in the glyph list in app.scss. */
export type IconName =
    | 'chevron-down'
    | 'house'
    | 'user-group'
    | 'tv'
    | 'store'
    | 'users'
    | 'comment-dots'
    | 'bell'
    | 'bookmark'
    | 'magnifying-glass'
    | 'gear'
    | 'moon'
    | 'sun'
    | 'right-from-bracket'
    | 'people-group'
    | 'envelope-circle-check'
    | 'circle-check'
    | 'clock'
    | 'triangle-exclamation';

export function Icon({ name, className = '' }: { name: IconName; className?: string }) {
    return <i aria-hidden="true" className={`fa-solid fa-${name} ${className}`} />;
}

export function Logo({ large = false }: { large?: boolean }) {
    return (
        <span className={large ? 'logo logo-large' : 'logo'}>
            <Icon name="people-group" />
        </span>
    );
}

/** Shows the moon in the light theme and the sun in the dark one, on server and browser alike. */
export function ThemeIcon() {
    return (
        <>
            <Icon name="moon" className="dark:hidden" />
            <Icon name="sun" className="hidden dark:inline-block" />
        </>
    );
}
