import { Link, usePage } from '@inertiajs/react';
import { useId } from 'react';

import { useT, type Key } from '../lib/i18n';
import { currentOf, isStaticPage } from '../lib/nav';
import { toggleTheme } from '../lib/theme';
import type { NavItem } from '../types';
import { AppIcon } from './AppIcon';
import { ThemeIcon } from './icons';

function FooterLinks({ items, className }: { items: NavItem[]; className: string }) {
    const t = useT();
    const { url } = usePage();

    return (
        <ul className={className}>
            {items.map((item) => (
                <li key={item.key}>
                    <Link
                        href={item.path}
                        prefetch={isStaticPage(item.path)}
                        aria-current={currentOf(url, item.path)}
                        className="footer-link"
                    >
                        <AppIcon name={item.icon} size="sm" />
                        {t(`nav.${item.key}` as Key)}
                    </Link>
                </li>
            ))}
        </ul>
    );
}

function Column({ title, items }: { title: string; items: NavItem[] }) {
    const id = useId();

    return (
        <nav aria-labelledby={id}>
            <h2 id={id} className="footer-title">
                {title}
            </h2>
            <FooterLinks items={items} className="footer-list" />
        </nav>
    );
}

function Signature() {
    const { name, year } = usePage().props;

    return (
        <p className="muted">
            © {year} {name}
        </p>
    );
}

/** The help and rules links alone, for where a full footer cannot be reached or would distract. */
export function CompactFooter({ className = '' }: { className?: string }) {
    const t = useT();
    const { navigation } = usePage().props;
    if (!navigation) return null;
    const { help, rules } = navigation.footer;

    return (
        <footer className={`site-footer site-footer-compact ${className}`}>
            <nav aria-label={t('footer.label')}>
                <FooterLinks items={[...help, ...rules]} className="footer-row" />
            </nav>
            <Signature />
        </footer>
    );
}

/** The footer of every screen. It holds only what the server says this visitor may open. */
export function SiteFooter() {
    const t = useT();
    const { navigation } = usePage().props;
    if (!navigation) return null;
    const { sections, account, help, rules } = navigation.footer;
    const columns: [Key, NavItem[]][] = [
        ['footer.sections', sections],
        ['footer.account', account],
        ['footer.help', help],
        ['footer.rules', rules],
    ];

    return (
        <footer className="site-footer">
            <div className="footer-columns">
                {columns
                    .filter(([, items]) => items.length > 0)
                    .map(([title, items]) => (
                        <Column key={title} title={t(title)} items={items} />
                    ))}
            </div>
            <div className="footer-base">
                <Signature />
                <button type="button" onClick={toggleTheme} className="btn btn-secondary">
                    <ThemeIcon />
                    {t('theme.toggle')}
                </button>
            </div>
        </footer>
    );
}
