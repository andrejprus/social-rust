import { useForm } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import type { IconName } from '../AppIcon';
import { Switch } from '../Choice';
import { FormCard } from '../Form';
import { Select } from '../Select';
import { Button } from '../ui';
import type { FeedDisplay } from './display';

type Choice = [string, string, IconName];

/** How the feed looks: a form of its own, so that saving the other settings leaves it be. */
export function FeedDisplayForm({ display, teasers }: { display: FeedDisplay; teasers: number[] }) {
    const t = useT();
    const form = useForm({
        layout: display.layout as string,
        text_width: display.textWidth as string,
        teaser: display.teaser,
        reading_time: display.readingTime,
        dates: display.dates as string,
        language: display.language,
        avatars: display.avatars as string,
        source_path: display.sourcePath,
        actions: display.actions as string,
        rare_in_menu: display.rareInMenu,
        hints: display.hints,
        swipe: display.swipe as string,
        focus: display.focus,
        reader_width: display.readerWidth as string,
        night_rollup: display.nightRollup,
        day_rollup: display.dayRollup,
    });
    const select = (
        name: 'layout' | 'text_width' | 'dates' | 'avatars' | 'actions' | 'swipe' | 'reader_width',
        label: string,
        icon: IconName,
        choices: Choice[],
    ) => (
        <Select
            label={label}
            name={name}
            icon={icon}
            value={form.data[name]}
            options={choices.map(([value, label, icon]) => ({ value, label, icon }))}
            onChange={(value) => form.setData(name, value)}
            error={form.errors[name]}
        />
    );
    const toggle = (
        name:
            | 'reading_time'
            | 'language'
            | 'source_path'
            | 'rare_in_menu'
            | 'hints'
            | 'focus'
            | 'night_rollup'
            | 'day_rollup',
        label: string,
        icon: IconName,
    ) => (
        <Switch
            label={label}
            icon={icon}
            name={name}
            checked={form.data[name]}
            onChange={(event) => form.setData(name, event.target.checked)}
        />
    );

    return (
        <FormCard
            title={t('feed.view_title')}
            intro={<p className="muted">{t('feed.view_intro')}</p>}
            onSubmit={() => form.put('/settings/feed/view', { preserveScroll: true })}
        >
            {select('layout', t('feed.view_layout'), 'columns', [
                ['cards', t('feed.layout_cards'), 'card'],
                ['columns', t('feed.layout_columns'), 'columns'],
                ['grid', t('feed.layout_grid'), 'album'],
                ['list', t('feed.layout_list'), 'list'],
            ])}
            {select('text_width', t('feed.view_text_width'), 'wider', [
                ['usual', t('feed.text_usual'), 'list'],
                ['wide', t('feed.text_wide'), 'wider'],
            ])}
            <Select
                label={t('feed.view_teaser')}
                name="teaser"
                icon="expand"
                value={String(form.data.teaser)}
                options={teasers.map((count) => ({
                    value: String(count),
                    label: count ? t('feed.teaser_chars', { count }) : t('feed.teaser_all'),
                    icon: count ? ('collapse' as const) : ('expand' as const),
                }))}
                onChange={(count) => form.setData('teaser', Number(count))}
                error={form.errors.teaser}
            />
            {toggle('reading_time', t('feed.view_reading_time'), 'clock')}
            {select('dates', t('feed.view_dates'), 'calendar', [
                ['relative', t('feed.dates_relative'), 'history'],
                ['full', t('feed.dates_full'), 'calendar'],
            ])}
            {toggle('language', t('feed.view_language'), 'about')}
            {select('avatars', t('feed.view_avatars'), 'user', [
                ['photo', t('feed.avatars_photo'), 'photo'],
                ['initials', t('feed.avatars_initials'), 'user'],
            ])}
            {toggle('source_path', t('feed.view_source_path'), 'rss')}
            {select('actions', t('feed.view_actions'), 'settings', [
                ['top', t('feed.actions_top'), 'move-up'],
                ['bottom', t('feed.actions_bottom'), 'move-down'],
            ])}
            {toggle('rare_in_menu', t('feed.view_rare'), 'list')}
            {toggle('hints', t('feed.view_hints'), 'about')}
            {select('swipe', t('feed.view_swipe'), 'forward', [
                ['off', t('feed.swipe_off'), 'pause'],
                ['left', t('feed.swipe_left'), 'back'],
                ['right', t('feed.swipe_right'), 'forward'],
            ])}
            {toggle('focus', t('feed.view_focus'), 'reveal')}
            {select('reader_width', t('feed.reader_width'), 'wider', [
                ['narrow', t('feed.width_narrow'), 'narrower'],
                ['usual', t('feed.width_usual'), 'list'],
                ['wide', t('feed.width_wide'), 'wider'],
            ])}
            {toggle('night_rollup', t('feed.view_night'), 'moon')}
            {toggle('day_rollup', t('feed.view_day'), 'calendar')}
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}
