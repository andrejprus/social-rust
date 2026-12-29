import { useEffect, useState } from 'react';

export function useTheme() {
    const [dark, setDark] = useState(() => document.documentElement.classList.contains('dark'));

    useEffect(() => {
        document.documentElement.classList.toggle('dark', dark);
    }, [dark]);

    return {
        dark,
        toggle: () => {
            localStorage.setItem('theme', dark ? 'light' : 'dark');
            setDark(!dark);
        },
    };
}
