import { Link, router } from '@inertiajs/react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { Button, buttonClass } from '../components/ui';
import { useT, type Key } from '../lib/i18n';
import { lastVisit } from '../lib/loading';
import { inGuest } from '../layouts/frames';

interface Screen {
    title: Key;
    text: Key;
    icon: IconName;
    /** Asking again later may work. */
    passing?: boolean;
}

const screens: Record<number, Screen> = {
    403: { title: 'error.403_title', text: 'error.403', icon: 'forbidden' },
    404: { title: 'error.404_title', text: 'error.404', icon: 'search' },
    419: { title: 'error.419_title', text: 'error.419', icon: 'joined', passing: true },
    429: { title: 'error.429_title', text: 'error.429', icon: 'joined', passing: true },
    500: { title: 'error.500_title', text: 'error.500', icon: 'error', passing: true },
    503: { title: 'error.503_title', text: 'error.503', icon: 'refresh', passing: true },
};

const generic: Screen = { title: 'state.error_title', text: 'error.generic', icon: 'error', passing: true };

export default function Error({ error }: { error: { status: number; message: string } }) {
    const t = useT();
    const screen = screens[error.status] ?? generic;
    // Asking for the address of a failed submission again would not send it again.
    const retry = screen.passing === true && lastVisit.method === 'get';

    return (
        <>
            <div className="error-page">
                <AppIcon name={screen.icon} size="lg" className="state-icon" />
                <p className="error-code">{t('error.code', { status: error.status })}</p>
                <h1 className="title-page">{t(screen.title)}</h1>
                <p role="alert">{t(screen.text)}</p>
                <div className="error-actions">
                    {retry && (
                        <Button type="button" icon="refresh" onClick={() => router.reload()}>
                            {t('state.retry')}
                        </Button>
                    )}
                    <Link href="/" className={buttonClass(retry ? 'secondary' : 'primary')}>
                        <AppIcon name="home" />
                        {t('nav.home')}
                    </Link>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="back"
                        onClick={() => (window.history.length > 1 ? window.history.back() : router.visit('/'))}
                    >
                        {t('error.back')}
                    </Button>
                </div>
            </div>
        </>
    );
}

Error.layout = inGuest<{ error: { status: number } }>(({ error }, t) => ({
    title: t((screens[error.status] ?? generic).title),
    variant: 'focused',
}));
