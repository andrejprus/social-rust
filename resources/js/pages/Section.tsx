import type { IconName } from '../components/AppIcon';
import { EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT } from '../lib/i18n';

type Section = 'people' | 'messages' | 'groups' | 'videos' | 'marketplace' | 'notifications' | 'saved';

const icons: Record<Section, IconName> = {
    friends: 'friends',
    messages: 'messages',
    groups: 'groups',
    videos: 'videos',
    marketplace: 'market',
    notifications: 'notifications',
    saved: 'saved',
};

export default function SectionPage({ section }: { section: Section }) {
    const t = useT();
    const title = t(`nav.${section}`);

    return (
        <AppLayout title={title}>
            <h1 className="title-page">{title}</h1>
            <EmptyState icon={icons[section]} title={t('section.unavailable_title')} text={t(`section.${section}`)} />
        </AppLayout>
    );
}
