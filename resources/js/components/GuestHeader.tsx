import { Link, usePage } from '@inertiajs/react';

import { useT } from '../lib/i18n';
import { currentOf } from '../lib/nav';
import { toggleTheme } from '../lib/theme';
import { AppIcon } from './AppIcon';
import { ContextHelp } from './ContextHelp';
import { Disclosure } from './Disclosure';
import { IconButton } from './IconButton';
import { LanguageSwitcher } from './LanguageSwitcher';
import { Logo } from './icons';
import { OfflineBar } from './NetworkStatus';
import { Tooltip } from './Tooltip';
import { buttonClass } from './ui';

/**
 * The bar of every screen outside the application: home, signing in, joining and the theme.
 * `quiet` on a screen with a card of its own, whose button is the only primary one.
 */
export function GuestHeader({ quiet = false }: { quiet?: boolean }) {
    const t = useT();
    const { url, props } = usePage();
    const { name, user } = props;

    return (
        <header className="guest-bar">
            <div className="guest-bar-row">
                <Tooltip text={t('nav.home')} align="start">
                    <Link href="/" aria-label={`${name}: ${t('nav.home')}`} className="guest-home">
                        <Logo />
                        <span className="max-sm:hidden">{name}</span>
                    </Link>
                </Tooltip>
                {!user && (
                    <div className="guest-actions">
                        <Link
                            href="/login"
                            aria-current={currentOf(url, '/login')}
                            className={`${buttonClass('secondary')} guest-action`}
                        >
                            <AppIcon name="login" />
                            {t('auth.login')}
                        </Link>
                        <Link
                            href="/register"
                            aria-current={currentOf(url, '/register')}
                            className={`${buttonClass(quiet ? 'secondary' : 'primary')} guest-action`}
                        >
                            <AppIcon name="user-plus" />
                            {t('auth.create_account')}
                        </Link>
                    </div>
                )}
                <div className="guest-theme">
                    <LanguageSwitcher />
                    <Disclosure label={t('help.context')} icon="help">
                        <ContextHelp />
                    </Disclosure>
                    <IconButton
                        icon="theme"
                        label={t('theme.toggle')}
                        align="end"
                        className="btn-round"
                        onClick={toggleTheme}
                    />
                </div>
            </div>
            <OfflineBar />
        </header>
    );
}
