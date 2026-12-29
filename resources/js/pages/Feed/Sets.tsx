import { Deferred, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { newSet, SetFields } from '../../components/feed/SetFields';
import { SetReach } from '../../components/feed/SetReach';
import { SetCover, type Cover, type SetCard } from '../../components/feed/sets';
import { Pending } from '../../components/Loading';
import { Menu } from '../../components/Menu';
import { SortableList } from '../../components/SortableList';
import { ErrorState } from '../../components/States';
import { When } from '../../components/When';
import { buttonClass, EmptyState, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';

interface Props {
    sets: SetCard[];
    covers: Cover[];
    windows: number[];
    limit: number;
    today: string;
    /** New posts in each set since it was last opened; read after the page. */
    counts?: Record<string, number>;
}

export default function FeedSets({ sets, covers, windows, limit, today, counts }: Props) {
    const t = useT();
    const page = usePage();
    const { errors } = page.props;
    const action = useAction<'order' | 'remove' | 'fork'>();
    const [reaching, setReaching] = useState<number | null>(null);
    const [removing, setRemoving] = useState<SetCard | null>(null);
    const quiet = { only: ['sets', 'counts', 'status', 'navigation'], preserveScroll: true, preserveState: true };
    const failed = page.rescuedProps?.includes('counts');

    return (
        <>
            <h1 className="title-page">{t('feedsets.title')}</h1>
            <p className="muted">{t('feedsets.intro')}</p>
            <div className="flex flex-wrap gap-2">
                <Link href="/feed/sets/compare" className={buttonClass('secondary')}>
                    <AppIcon name="compare" />
                    {t('feedsets.compare')}
                </Link>
                <Link href="/feed?tab=all" className={buttonClass('secondary')}>
                    <AppIcon name="home" />
                    {t('feed.to_everything')}
                </Link>
            </div>
            {sets.length === 0 ? (
                <EmptyState icon="list" title={t('feedsets.none_title')} text={t('feedsets.none_text')} />
            ) : (
                <section className="card-body form-stack" aria-labelledby="sets">
                    <h2 id="sets" className="title-card label-icon">
                        <AppIcon name="list-numbers" />
                        {t('feedsets.list')}
                    </h2>
                    <p className="muted">{t('feedsets.order_hint')}</p>
                    {failed && (
                        <ErrorState
                            text={t('feedsets.count_failed')}
                            onRetry={() => router.reload({ only: ['counts'] })}
                        />
                    )}
                    <SortableList
                        label={t('feedsets.list')}
                        items={sets}
                        keyOf={(set) => String(set.id)}
                        nameOf={(set) => set.name}
                        disabled={action.running === 'order'}
                        onReorder={(next) =>
                            router
                                .optimistic<{ sets: SetCard[] }>(() => ({ sets: next }))
                                .put(
                                    '/feed/sets/order',
                                    { sets: next.map((set) => set.id) },
                                    action.track('order', quiet),
                                )
                        }
                    >
                        {(set) => (
                            <div className="min-w-0 flex-1">
                                <div className="flex items-start gap-3">
                                    <SetCover cover={set.cover} />
                                    <div className="min-w-0 flex-1">
                                        <Link
                                            href={`/feed/sets/${set.id}`}
                                            className="link font-semibold break-words"
                                            aria-label={t('feedsets.edit_named', { name: set.name })}
                                        >
                                            {set.name}
                                        </Link>
                                        {set.description && <p className="muted break-words">{set.description}</p>}
                                        <p className="muted">{t('feedsets.sources_count', { count: set.sources })}</p>
                                    </div>
                                    <Menu
                                        label={t('feedsets.menu_named', { name: set.name })}
                                        icon="expand"
                                        trigger={<AppIcon name="list" />}
                                        triggerClass="control-button"
                                        busy={action.running === 'fork'}
                                        items={[
                                            {
                                                label: t('feedsets.manage'),
                                                icon: 'edit',
                                                href: `/feed/sets/${set.id}`,
                                            },
                                            {
                                                label: t('feedsets.reach'),
                                                icon: 'settings',
                                                onSelect: () => setReaching(set.id),
                                            },
                                            {
                                                label: t('feedsets.fork'),
                                                icon: 'duplicate',
                                                onSelect: () =>
                                                    router.post(
                                                        `/feed/sets/${set.id}/fork`,
                                                        {},
                                                        action.track('fork', {}),
                                                    ),
                                            },
                                            {
                                                label: t('feedsets.delete'),
                                                icon: 'delete',
                                                onSelect: () => setRemoving(set),
                                            },
                                        ]}
                                    />
                                </div>
                                <p className="chips">
                                    {!failed && !set.hidden && (
                                        <Deferred
                                            data="counts"
                                            fallback={<Pending busy label={t('feedsets.counting')} />}
                                        >
                                            <span className="status status-quiet">
                                                <AppIcon name="pending" />
                                                {t('feedsets.new_count', { count: counts?.[set.id] ?? 0 })}
                                            </span>
                                        </Deferred>
                                    )}
                                    {set.hotkey !== null && (
                                        <span className="status status-quiet">
                                            <AppIcon name="key" />
                                            {t('feedsets.badge_hotkey', { key: set.hotkey })}
                                        </span>
                                    )}
                                    {(set.onHome || set.startsHome) && (
                                        <span className="status status-quiet">
                                            <AppIcon name="home" />
                                            {t(set.startsHome ? 'feedsets.badge_start' : 'feedsets.badge_home')}
                                        </span>
                                    )}
                                    {set.copied && (
                                        <span className="status status-quiet">
                                            <AppIcon name="copy" />
                                            {t('feedsets.badge_copied')}
                                        </span>
                                    )}
                                    {set.hidden && (
                                        <span className="status status-warn">
                                            <AppIcon name="hide" />
                                            {t('feedsets.badge_hidden')}
                                        </span>
                                    )}
                                </p>
                                {set.hidden && set.hiddenUntil ? (
                                    <p className="muted">
                                        <When text="feedsets.hidden_until" at={`${set.hiddenUntil}T12:00:00Z`} />
                                    </p>
                                ) : (
                                    <Link
                                        href={`/feed?set=${set.id}`}
                                        className={buttonClass('secondary')}
                                        aria-label={t('feedsets.open_named', { name: set.name })}
                                    >
                                        <AppIcon name="reveal" />
                                        {t('feedsets.open')}
                                    </Link>
                                )}
                            </div>
                        )}
                    </SortableList>
                    <ErrorText>{errors.sets ?? errors.limit}</ErrorText>
                </section>
            )}
            {sets.length < limit && (
                <SetFields
                    title={t('feedsets.create_title')}
                    url="/feed/sets"
                    method="post"
                    initial={newSet}
                    covers={covers}
                    windows={windows}
                />
            )}
            <SetReach
                set={sets.find((set) => set.id === reaching) ?? null}
                today={today}
                onClose={() => setReaching(null)}
            />
            <ConfirmDialog
                open={removing !== null}
                title={t('feedsets.delete_title')}
                text={removing ? t('feedsets.delete_text', { name: removing.name }) : ''}
                confirmLabel={t('feedsets.delete')}
                icon="delete"
                busy={action.running === 'remove'}
                onClose={() => setRemoving(null)}
                onConfirm={() =>
                    router.delete(`/feed/sets/${removing!.id}`, {
                        ...action.track('remove', quiet),
                        onSuccess: () => setRemoving(null),
                    })
                }
            />
        </>
    );
}

FeedSets.layout = inApp((_, t) => ({ title: t('feedsets.title') }));
