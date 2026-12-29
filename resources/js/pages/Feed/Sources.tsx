import { useState } from 'react';

import { FollowByAddress } from '../../components/feed/FollowByAddress';
import { MuteDialog } from '../../components/feed/Mutes';
import { Favourites, PeopleSources } from '../../components/feed/PeopleSources';
import { Returns } from '../../components/feed/Returns';
import { Accidental, Compare, Review } from '../../components/feed/SourceReview';
import type {
    Addition,
    MuteTarget,
    Source,
    SourceAudit,
    SourceComparison,
    SourcePreview,
    SourceReturn,
    TopicSource,
} from '../../components/feed/sources';
import { TopicSources } from '../../components/feed/TopicSources';
import { useT } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';

export default function FeedSources({
    follows,
    people,
    topics,
    returns,
    accidental,
    preview,
    comparison,
    audit,
}: {
    /** Following people is part of the friends module, which can be switched off. */
    follows: boolean;
    people: Source[];
    topics: TopicSource[];
    returns: SourceReturn[];
    accidental: Addition[];
    preview: SourcePreview | null;
    comparison: { found: SourceComparison | null } | null;
    /** Comes after the page. */
    audit?: SourceAudit;
}) {
    const t = useT();
    const [muting, setMuting] = useState<MuteTarget | null>(null);

    return (
        <>
            <h1 className="title-page">{t('feed.sources')}</h1>
            <FollowByAddress preview={preview} follows={follows} />
            {follows && <Favourites people={people} />}
            <PeopleSources people={people} follows={follows} onMute={setMuting} />
            <TopicSources topics={topics} onMute={setMuting} />
            <Returns returns={returns} />
            <Accidental added={accidental} />
            <Review audit={audit} />
            <Compare people={people} found={comparison?.found ?? null} />
            <MuteDialog target={muting} onClose={() => setMuting(null)} />
        </>
    );
}

FeedSources.layout = inApp((_, t) => ({ title: t('feed.sources') }));
