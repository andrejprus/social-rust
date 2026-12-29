import { Link, usePage } from '@inertiajs/react';

import { helpTopicOf, helpTopics } from '../lib/help';
import { useT } from '../lib/i18n';
import { AppIcon, type IconName } from './AppIcon';

/** An empty panel of the header with the way to its full screen. */
export function Panel({
    icon,
    title,
    text,
    href,
    open,
}: {
    icon: IconName;
    title: string;
    text: string;
    href: string;
    open: string;
}) {
    return (
        <div className="panel">
            <h2 className="title-card label-icon">
                <AppIcon name={icon} />
                {title}
            </h2>
            <p className="muted">{text}</p>
            <Link href={href} className="link">
                <AppIcon name="forward" />
                {open}
            </Link>
        </div>
    );
}

/** What can be done on this screen, and the way to its part of the help page. */
export function ContextHelp() {
    const t = useT();
    const { url } = usePage();
    const topic = helpTopicOf(url);

    return (
        <Panel
            icon={helpTopics[topic]}
            title={t(`help.${topic}_title`)}
            text={t(`help.${topic}_text`)}
            href={`/help#${topic}`}
            open={t('help.open')}
        />
    );
}
