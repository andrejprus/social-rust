import { EmptyState } from '../components/ui';
import AppLayout from '../layouts/AppLayout';
import { useT } from '../lib/i18n';

type Section = 'friends' | 'messages' | 'groups' | 'videos' | 'marketplace' | 'notifications' | 'saved';

export default function SectionPage({ section }: { section: Section }) {
    const t = useT();
    const title = t(`nav.${section}`);

    return (
        <AppLayout title={title}>
            <h1 className="text-2xl font-bold">{title}</h1>
            <EmptyState title={t('section.unavailable_title')} text={t(`section.${section}`)} />
        </AppLayout>
    );
}
