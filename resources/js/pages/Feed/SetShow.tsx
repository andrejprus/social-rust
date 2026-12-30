import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { CopyLink } from '../../components/CopyLink';
import { ConfirmDialog } from '../../components/Dialog';
import { SetCriteria, SetSources } from '../../components/feed/SetComposition';
import { SetFields } from '../../components/feed/SetFields';
import { SetPicture } from '../../components/feed/SetPicture';
import { SetReach } from '../../components/feed/SetReach';
import { SetTest } from '../../components/feed/SetTest';
import { SetCover, type Cover, type Named, type SetCard } from '../../components/feed/sets';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

interface Props {
    set: SetCard & {
        matchAll: boolean;
        windowDays: number;
        followUpdates: boolean;
        inheritCriteria: boolean;
        shareToken: string | null;
    };
    sources: Named[];
    criteria: Named[];
    authors: PersonSummary[];
    topics: string[];
    nestable: { id: number; name: string }[];
    /** The set this one was copied from, while it can still be seen. */
    origin: { name: string; waiting: boolean } | null;
    languages: string[];
    covers: Cover[];
    windows: number[];
    groups: number;
    today: string;
}

export default function FeedSetShow({
    set,
    sources,
    criteria,
    authors,
    topics,
    nestable,
    origin,
    languages,
    covers,
    windows,
    groups,
    today,
}: Props) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'apply' | 'share' | 'fork' | 'remove'>();
    const [reaching, setReaching] = useState(false);
    const [removing, setRemoving] = useState(false);
    const quiet = { preserveScroll: true, preserveState: true };

    return (
        <>
            <h1 className="title-page label-icon break-words">
                <SetCover cover={set.cover} picture={set.picture} />
                {set.name}
            </h1>
            {set.description && <p className="muted break-words">{set.description}</p>}
            <div className="flex flex-wrap gap-2">
                <Link href={`/feed?set=${set.id}`} className={buttonClass()}>
                    <AppIcon name="reveal" />
                    {t('feedsets.open')}
                </Link>
                <Button type="button" variant="secondary" icon="settings" onClick={() => setReaching(true)}>
                    {t('feedsets.reach')}
                </Button>
                <Link href="/feed/sets" className={buttonClass('secondary')}>
                    <AppIcon name="back" />
                    {t('feedsets.title')}
                </Link>
            </div>
            {origin && (
                <section className="card-body flex flex-wrap items-center justify-between gap-2">
                    <span className="label-icon break-words">
                        <AppIcon name="copy" />
                        {t(origin.waiting ? 'feedsets.origin_waiting' : 'feedsets.origin', { name: origin.name })}
                    </span>
                    {origin.waiting && (
                        <Button
                            type="button"
                            icon="refresh"
                            busy={action.running === 'apply'}
                            onClick={() =>
                                router.post(`/feed/sets/${set.id}/updates`, {}, action.track('apply', quiet))
                            }
                        >
                            {t('feedsets.apply')}
                        </Button>
                    )}
                </section>
            )}
            <SetSources set={set.id} sources={sources} authors={authors} topics={topics} nestable={nestable} />
            <SetCriteria
                set={set.id}
                criteria={criteria}
                authors={authors}
                topics={topics}
                languages={languages}
                groups={groups}
            />
            <SetFields
                // What an update brought is what the fields show.
                key={`${set.matchAll}-${set.windowDays}`}
                title={t('feedsets.settings_title')}
                url={`/feed/sets/${set.id}`}
                method="put"
                initial={{
                    name: set.name,
                    description: set.description,
                    cover: set.cover,
                    match_all: set.matchAll,
                    window_days: String(set.windowDays),
                    follow_updates: set.followUpdates,
                    inherit_criteria: set.inheritCriteria,
                }}
                covers={covers}
                windows={windows}
                copied={origin !== null}
            />
            <SetPicture set={set.id} picture={set.picture ?? null} />
            <SetTest set={set.id} />
            <section className="card-body form-stack" aria-labelledby="share">
                <h2 id="share" className="title-card label-icon">
                    <AppIcon name="send" />
                    {t('feedsets.share_title')}
                </h2>
                <p className="muted">{t('feedsets.share_text')}</p>
                {set.shareToken && <CopyLink path={`/feed/shared/${set.shareToken}`} />}
                <Button
                    type="button"
                    variant="secondary"
                    icon={set.shareToken ? 'lock' : 'link'}
                    busy={action.running === 'share'}
                    onClick={() =>
                        set.shareToken
                            ? router.delete(`/feed/sets/${set.id}/share`, action.track('share', quiet))
                            : router.put(`/feed/sets/${set.id}/share`, {}, action.track('share', quiet))
                    }
                >
                    {t(set.shareToken ? 'feedsets.unshare' : 'feedsets.share')}
                </Button>
            </section>
            <div className="flex flex-wrap gap-2">
                <Button
                    type="button"
                    variant="secondary"
                    icon="duplicate"
                    busy={action.running === 'fork'}
                    onClick={() => router.post(`/feed/sets/${set.id}/fork`, {}, action.track('fork', {}))}
                >
                    {t('feedsets.fork')}
                </Button>
                <Button type="button" variant="danger" icon="delete" onClick={() => setRemoving(true)}>
                    {t('feedsets.delete')}
                </Button>
            </div>
            <ErrorText>{errors.limit}</ErrorText>
            <SetReach set={reaching ? set : null} today={today} onClose={() => setReaching(false)} />
            <ConfirmDialog
                open={removing}
                title={t('feedsets.delete_title')}
                text={t('feedsets.delete_text', { name: set.name })}
                confirmLabel={t('feedsets.delete')}
                icon="delete"
                busy={action.running === 'remove'}
                onClose={() => setRemoving(false)}
                onConfirm={() => router.delete(`/feed/sets/${set.id}`, action.track('remove', {}))}
            />
        </>
    );
}

FeedSetShow.layout = inApp<Props>(({ set }) => ({ title: set.name }));
