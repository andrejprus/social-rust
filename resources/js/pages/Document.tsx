import { Link, usePage } from '@inertiajs/react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { helpTopics, type HelpTopic } from '../lib/help';
import AppLayout from '../layouts/AppLayout';
import GuestLayout from '../layouts/GuestLayout';
import { useT } from '../lib/i18n';

export type DocumentName =
    | 'terms'
    | 'privacy'
    | 'about'
    | 'help'
    | 'contact'
    | 'report'
    | 'community_rules'
    | 'cookies';

const icons: Record<DocumentName, IconName> = {
    terms: 'terms',
    privacy: 'privacy',
    about: 'about',
    help: 'help',
    contact: 'contact',
    report: 'report',
    community_rules: 'rules',
    cookies: 'cookies',
};

/** The texts that carry the version a person accepts when joining. */
const agreed: DocumentName[] = ['terms', 'privacy'];

export default function Document({ document, version }: { document: DocumentName; version: string }) {
    const t = useT();
    const { user } = usePage().props;
    const title = t(`document.${document}`);

    const article = (
        <article className="card-body document">
            <h1 className="title-page label-icon">
                <AppIcon name={icons[document]} size="lg" />
                {title}
            </h1>
            {agreed.includes(document) && <p className="muted">{t('document.placeholder', { version })}</p>}
            <p>{t(`document.${document}_text`)}</p>
            {document === 'help' &&
                (Object.keys(helpTopics) as HelpTopic[]).map((topic) => (
                    <section key={topic} id={topic} className="help-topic">
                        <h2 className="title-card label-icon">
                            <AppIcon name={helpTopics[topic]} />
                            {t(`help.${topic}_title`)}
                        </h2>
                        <p>{t(`help.${topic}_text`)}</p>
                    </section>
                ))}
            {user ? (
                <Link href="/" className="link">
                    <AppIcon name="home" />
                    {t('nav.home')}
                </Link>
            ) : (
                <Link href="/register" className="link">
                    <AppIcon name="user-plus" />
                    {t('auth.create_account')}
                </Link>
            )}
        </article>
    );

    // A signed-in reader keeps the header they came with, and with it the way back and out.
    return user ? (
        <AppLayout title={title} sidebars={false}>
            {article}
        </AppLayout>
    ) : (
        <GuestLayout title={title} variant="document">
            {article}
        </GuestLayout>
    );
}
