const paths = {
    home: 'M3 11.5 12 4l9 7.5M5.5 10v10h5v-6h3v6h5V10',
    friends:
        'M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm-6.5 9a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 6.5M18 14.5a6.5 6.5 0 0 1 3.5 5.5',
    videos: 'M3 6.5h13v11H3zM16 10l5-3v10l-5-3',
    marketplace: 'M4 10v10h16V10M3 10l2-6h14l2 6a3 3 0 0 1-6 0 3 3 0 0 1-6 0 3 3 0 0 1-6 0Zm7 10v-5h4v5',
    groups: 'M12 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6ZM5.5 13a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Zm13 0a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5ZM7 21v-3a5 5 0 0 1 10 0v3M2 19v-1a3.5 3.5 0 0 1 5-3.2M22 19v-1a3.5 3.5 0 0 0-5-3.2',
    messages: 'M4 5h16v11H9l-5 4z',
    notifications: 'M6 16V10a6 6 0 0 1 12 0v6l2 2H4zM10 21h4',
    saved: 'M6 3h12v18l-6-4-6 4z',
    search: 'M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13Zm5-1.5L20 20',
    settings: 'M4 7h10m4 0h2M4 17h2m4 0h10M16 4.5v5M8 14.5v5',
    moon: 'M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z',
    sun: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Zm0-6v2m0 16v2M4 12H2m20 0h-2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5',
    logout: 'M10 4H5v16h5M15 8l4 4-4 4m4-4H9',
};

export type IconName = keyof typeof paths;

export function Icon({ name, className = 'h-5 w-5' }: { name: IconName; className?: string }) {
    return (
        <svg
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.8"
            strokeLinecap="round"
            strokeLinejoin="round"
            aria-hidden="true"
            className={className}
        >
            <path d={paths[name]} />
        </svg>
    );
}

/** SocialRust's own mark: two linked people inside a rounded tile. */
export function Logo({ className = 'h-10 w-10' }: { className?: string }) {
    return (
        <svg viewBox="0 0 40 40" aria-hidden="true" className={`shrink-0 ${className}`}>
            <rect width="40" height="40" rx="12" fill="#c2410c" />
            <circle cx="15" cy="15" r="5" fill="#fff" />
            <circle cx="27" cy="17" r="4" fill="#fed7aa" />
            <path d="M6 32c1-7 5-10 9-10s8 3 9 10z" fill="#fff" />
            <path d="M25 32c0-4-1-6-2-8 1.500-1 3-1.500 5-1.500 3.500 0 6.500 3 7 9.500z" fill="#fed7aa" />
        </svg>
    );
}
