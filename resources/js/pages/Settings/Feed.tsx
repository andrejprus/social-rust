import { useForm } from '@inertiajs/react';

import { RadioGroup, Switch } from '../../components/Choice';
import type { FeedDisplay } from '../../components/feed/display';
import { FeedChoices, type Decision } from '../../components/feed/FeedChoices';
import { FeedDisplayForm } from '../../components/feed/FeedDisplayForm';
import { FormCard } from '../../components/Form';
import { FeedTune, type Priorities } from '../../components/feed/FeedTune';
import { orderIcons, tabIcons, type FeedOrder, type FeedTab } from '../../components/feed/types';
import { Select } from '../../components/Select';
import { Button } from '../../components/ui';
import { useT } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';

interface FeedSettingsValues {
    tab: FeedTab;
    openAt: 'top' | 'resume';
    rememberTab: boolean;
    autoRefresh: boolean;
    orderBy: FeedOrder;
    faveShare: number;
    sessionLimit: number;
    historyPrivate: boolean;
    historyDays: number;
    keys: boolean;
}

export default function FeedSettings({
    settings,
    shares,
    sessionLimits,
    historyDays,
    priorities,
    levels,
    gaps,
    topicCaps,
    display,
    teasers,
    choices,
}: {
    settings: FeedSettingsValues;
    shares: number[];
    sessionLimits: number[];
    historyDays: number[];
    priorities: Priorities;
    levels: number[];
    gaps: number[];
    topicCaps: number[];
    display: FeedDisplay;
    teasers: number[];
    choices?: Decision[];
}) {
    const t = useT();
    const form = useForm({
        tab: settings.tab,
        open_at: settings.openAt,
        remember_tab: settings.rememberTab,
        auto_refresh: settings.autoRefresh,
        order_by: settings.orderBy,
        fave_share: settings.faveShare,
        session_limit: settings.sessionLimit,
        history_private: settings.historyPrivate,
        history_days: settings.historyDays,
        keys: settings.keys,
    });

    return (
        <>
            <FormCard
                title={t('feed.settings_title')}
                intro={<p className="muted">{t('feed.settings_intro')}</p>}
                onSubmit={() => form.put('/settings/feed', { preserveScroll: true })}
            >
                <Select
                    label={t('feed.start_tab')}
                    name="tab"
                    icon="list"
                    value={form.data.tab}
                    options={(Object.keys(tabIcons) as FeedTab[]).map((tab) => ({
                        value: tab,
                        label: t(`feed.tab_${tab}`),
                        icon: tabIcons[tab],
                    }))}
                    onChange={(tab) => form.setData('tab', tab as FeedTab)}
                    error={form.errors.tab}
                />
                <Switch
                    label={t('feed.remember_tab')}
                    icon="saved"
                    name="remember_tab"
                    checked={form.data.remember_tab}
                    onChange={(event) => form.setData('remember_tab', event.target.checked)}
                />
                <RadioGroup
                    label={t('feed.open_at')}
                    name="open_at"
                    value={form.data.open_at}
                    options={[
                        { value: 'top', label: t('feed.open_top'), icon: 'move-up' },
                        { value: 'resume', label: t('feed.open_resume'), icon: 'history' },
                    ]}
                    onChange={(at) => form.setData('open_at', at as FeedSettingsValues['openAt'])}
                    error={form.errors.open_at}
                />
                <Switch
                    label={t('feed.auto_refresh')}
                    icon="refresh"
                    name="auto_refresh"
                    checked={form.data.auto_refresh}
                    onChange={(event) => form.setData('auto_refresh', event.target.checked)}
                />
                <p className="muted">{t('feed.auto_refresh_hint')}</p>
                <RadioGroup
                    label={t('feed.order')}
                    name="order_by"
                    value={form.data.order_by}
                    options={(Object.keys(orderIcons) as FeedOrder[]).map((order) => ({
                        value: order,
                        label: t(`feed.order_${order}`),
                        icon: orderIcons[order],
                    }))}
                    onChange={(order) => form.setData('order_by', order as FeedSettingsValues['orderBy'])}
                    error={form.errors.order_by}
                />
                <Select
                    label={t('feed.fave_share')}
                    name="fave_share"
                    icon="star"
                    value={String(form.data.fave_share)}
                    options={shares.map((share) => ({
                        value: String(share),
                        label: t('feed.share_percent', { percent: share }),
                        icon: 'star',
                    }))}
                    onChange={(share) => form.setData('fave_share', Number(share))}
                    error={form.errors.fave_share}
                />
                <p className="muted">{t('feed.fave_share_hint')}</p>
                <Select
                    label={t('feed.session_setting')}
                    name="session_limit"
                    icon="pause"
                    value={String(form.data.session_limit)}
                    options={sessionLimits.map((limit) => ({
                        value: String(limit),
                        label: limit ? t('feed.session_after', { count: limit }) : t('feed.session_never'),
                        icon: limit ? 'pause' : 'play',
                    }))}
                    onChange={(limit) => form.setData('session_limit', Number(limit))}
                    error={form.errors.session_limit}
                />
                <Switch
                    label={t('feed.keys_setting')}
                    icon="move-down"
                    name="keys"
                    checked={form.data.keys}
                    onChange={(event) => form.setData('keys', event.target.checked)}
                />
                <p className="muted">{t('feed.keys_hint')}</p>
                <Switch
                    label={t('feed.private_setting')}
                    icon="hide"
                    name="history_private"
                    checked={form.data.history_private}
                    onChange={(event) => form.setData('history_private', event.target.checked)}
                />
                <p className="muted">{t('feed.private_hint')}</p>
                <Select
                    label={t('feed.history_setting')}
                    name="history_days"
                    icon="history"
                    value={String(form.data.history_days)}
                    options={historyDays.map((days) => ({
                        value: String(days),
                        label: days ? t('feed.history_for', { count: days }) : t('feed.history_forever'),
                        icon: 'calendar',
                    }))}
                    onChange={(days) => form.setData('history_days', Number(days))}
                    error={form.errors.history_days}
                />
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>
            <FeedDisplayForm display={display} teasers={teasers} />
            <FeedTune
                priorities={priorities}
                levels={levels}
                gaps={gaps}
                topicCaps={topicCaps}
                applies={settings.orderBy !== 'newest'}
            />
            <FeedChoices choices={choices} />
        </>
    );
}

FeedSettings.layout = inSettings((_, t) => t('settings.feed'));
