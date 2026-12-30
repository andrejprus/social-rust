import { Link, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { RadioGroup } from '../../components/Choice';
import { FormCard } from '../../components/Form';
import { Select } from '../../components/Select';
import { Button, ErrorText, TextArea, buttonClass } from '../../components/ui';
import { useT, type Key } from '../../lib/i18n';
import type { BlockMode } from '../../types';
import { inSettings } from '../../layouts/frames';

export const durations = ['permanent', 'day', 'week', 'month'] as const;
export type Duration = (typeof durations)[number];

/** What each choice does. Only what is true today is listed. */
const effects: Record<BlockMode, [IconName, Key][]> = {
    block: [
        ['hide', 'block.effect_hidden'],
        ['unfriend', 'block.effect_ties'],
        ['link', 'block.effect_links'],
        ['lock', 'block.effect_silent'],
        ['everyone', 'block.effect_public'],
        ['refresh', 'block.effect_undo'],
    ],
    quiet: [
        ['hide', 'block.quiet_less'],
        ['lock', 'block.quiet_nothing'],
    ],
};

export default function Block({
    person,
    quietAvailable,
    sharedGroups = [],
}: {
    /** `id` when asked from their profile, else the `handle` that was typed. */
    person: { id: number | null; handle: string | null; name: string };
    quietAvailable: boolean;
    sharedGroups?: string[];
}) {
    const t = useT();
    const id = useId();
    const form = useForm(`block:${person.id ?? person.handle}`, {
        mode: 'block' as BlockMode,
        duration: 'permanent' as Duration,
        reason: '',
    });
    const errors = form.errors as Partial<Record<string, string>>;
    const title = t('block.title', { name: person.name });
    const submit = () => {
        const who = person.id === null ? { handle: person.handle } : { user: person.id };
        form.transform((data) => ({ ...data, ...who }));
        form.post('/settings/blocks', { preserveScroll: true });
    };

    return (
        <>
            <FormCard title={title} intro={<p className="muted">{t('block.intro')}</p>} onSubmit={submit}>
                {quietAvailable && (
                    <RadioGroup
                        label={t('block.mode')}
                        name="mode"
                        value={form.data.mode}
                        options={[
                            { value: 'block', label: t('block.mode_block'), icon: 'forbidden' },
                            { value: 'quiet', label: t('block.mode_quiet'), icon: 'hide' },
                        ]}
                        onChange={(mode) => form.setData('mode', mode as BlockMode)}
                        error={errors.mode}
                    />
                )}
                <section aria-labelledby={`${id}-effects`}>
                    <h3 id={`${id}-effects`} className="font-semibold">
                        {t('block.effects')}
                    </h3>
                    <ul className="rows">
                        {effects[form.data.mode].map(([icon, text]) => (
                            <li key={text} className="row">
                                <AppIcon name={icon} />
                                <span className="min-w-0 flex-1">{t(text)}</span>
                            </li>
                        ))}
                    </ul>
                </section>
                {sharedGroups.length > 0 && (
                    <section aria-labelledby={`${id}-groups`}>
                        <h3 id={`${id}-groups`} className="font-semibold">
                            {t('block.shared_groups')}
                        </h3>
                        <ul className="rows">
                            {sharedGroups.map((group) => (
                                <li key={group} className="row">
                                    <AppIcon name="groups" />
                                    <span className="min-w-0 flex-1 break-words">{group}</span>
                                </li>
                            ))}
                        </ul>
                    </section>
                )}
                <Select
                    label={t('block.duration')}
                    name="duration"
                    icon="calendar"
                    value={form.data.duration}
                    options={durations.map((duration) => ({
                        value: duration,
                        label: t(`block.duration_${duration}`),
                        icon: duration === 'permanent' ? 'lock' : 'calendar',
                    }))}
                    onChange={(duration) => form.setData('duration', duration as Duration)}
                    error={errors.duration}
                />
                <TextArea
                    label={t('block.reason')}
                    name="reason"
                    icon="lock"
                    maxLength={500}
                    value={form.data.reason}
                    onChange={(event) => form.setData('reason', event.target.value)}
                    error={errors.reason}
                />
                <p className="muted">{t('block.reason_hint')}</p>
                <ErrorText>{errors.user ?? errors.handle}</ErrorText>
                <div className="flex flex-wrap gap-2">
                    <Button variant="danger" icon="forbidden" busy={form.processing}>
                        {t(form.data.mode === 'quiet' ? 'block.submit_quiet' : 'block.submit')}
                    </Button>
                    <Link
                        href={person.id === null ? '/settings/blocks' : `/profiles/${person.id}`}
                        className={buttonClass('secondary')}
                    >
                        <AppIcon name="clear" />
                        {t('common.cancel')}
                    </Link>
                </div>
            </FormCard>
        </>
    );
}

Block.layout = inSettings<{ person: { name: string } }>(({ person }, t) => t('block.title', { name: person.name }));
