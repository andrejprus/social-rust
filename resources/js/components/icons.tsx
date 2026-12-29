import { AppIcon } from './AppIcon';

export function Logo({ large = false }: { large?: boolean }) {
    return (
        <span className={large ? 'logo logo-large' : 'logo'}>
            <AppIcon name="brand" />
        </span>
    );
}

/** Shows the moon in the light theme and the sun in the dark one, on server and browser alike. */
export function ThemeIcon() {
    return (
        <>
            <AppIcon name="moon" className="dark:hidden" />
            <AppIcon name="sun" className="hidden dark:inline-block" />
        </>
    );
}
