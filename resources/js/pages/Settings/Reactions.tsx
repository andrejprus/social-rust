import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';

import { RadioGroup, Switch } from '../../components/Choice';
import { FormCard } from '../../components/Form';
import type { ReactionKey } from '../../components/reactions/types';
import { Button, buttonClass } from '../../components/ui';
import { useT, type Key } from '../../lib/i18n';
import { inSettings } from '../../layouts/frames';

type Audience = 'only_me' | 'friends' | 'members';

const audienceIcons = { only_me: 'lock', friends: 'friends', members: 'groups' } as const;

export default function ReactionSettings({
    settings,
    keys,
    audiences,
    canDesign,
}: {
    settings: {
        preferred: ReactionKey;
        visibleTo: Audience;
        showCounts: boolean;
        hideUntilVoted: boolean;
        animate: boolean;
        vibrate: boolean;
        inActivity: boolean;
    };
    keys: ReactionKey[];
    audiences: Audience[];
    canDesign?: boolean;
}) {
    const t = useT();
    const form = useForm({
        preferred: settings.preferred,
        visible_to: settings.visibleTo,
        show_counts: settings.showCounts,
        hide_until_voted: settings.hideUntilVoted,
        animate: settings.animate,
        vibrate: settings.vibrate,
        in_activity: settings.inActivity,
    });
    const switches = [
        ['show_counts', 'reactions.show_counts', 'reveal'],
        ['hide_until_voted', 'reactions.hide_until_voted', 'hide'],
        ['animate', 'reactions.animate', 'play'],
        ['vibrate', 'reactions.vibrate', 'react'],
        ['in_activity', 'reactions.in_activity', 'history'],
    ] as const;

    return (
        <>
            <FormCard
                title={t('reactions.settings_title')}
                intro={<p className="muted">{t('reactions.settings_intro')}</p>}
                onSubmit={() => form.put('/settings/reactions', { preserveScroll: true })}
            >
                <RadioGroup
                    label={t('reactions.preferred')}
                    name="preferred"
                    value={form.data.preferred}
                    options={keys.map((key) => ({ value: key, label: t(`reactions.${key}` as Key), icon: key }))}
                    onChange={(key) => form.setData('preferred', key as ReactionKey)}
                    error={form.errors.preferred}
                />
                <RadioGroup
                    label={t('reactions.visible_to')}
                    name="visible_to"
                    value={form.data.visible_to}
                    options={audiences.map((audience) => ({
                        value: audience,
                        label: t(`reactions.audience_${audience}` as Key),
                        icon: audienceIcons[audience],
                    }))}
                    onChange={(audience) => form.setData('visible_to', audience as Audience)}
                    error={form.errors.visible_to}
                />
                {switches.map(([field, label, icon]) => (
                    <Switch
                        key={field}
                        label={t(label)}
                        icon={icon}
                        name={field}
                        checked={form.data[field]}
                        onChange={(event) => form.setData(field, event.target.checked)}
                    />
                ))}
                <Button icon="save" busy={form.processing}>
                    {t('common.save')}
                </Button>
            </FormCard>
            {canDesign && (
                <Link href="/reaction-sets" className={buttonClass('secondary')}>
                    <AppIcon name="react" />
                    {t('reaction_sets.title')}
                </Link>
            )}
        </>
    );
}

ReactionSettings.layout = inSettings((_, t) => t('settings.reactions'));
