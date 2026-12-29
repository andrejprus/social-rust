import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useT } from '../../lib/i18n';
import { Checkbox, RadioGroup } from '../Choice';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { deviceZone, MomentFields, type Wall } from '../posts/MomentFields';
import { Button, ErrorText, TextArea } from '../ui';
import type { DiscussionSettings } from './types';

const pad = (value: number) => String(value).padStart(2, '0');

/** A stored moment as the day and time it has on this device. */
function wall(at: string | null): Wall {
    const zone = deviceZone();
    if (!at) return { date: '', time: '', zone };

    const moment = new Date(at);

    return {
        date: `${moment.getFullYear()}-${pad(moment.getMonth() + 1)}-${pad(moment.getDate())}`,
        time: `${pad(moment.getHours())}:${pad(moment.getMinutes())}`,
        zone,
    };
}

/** When replies are taken, from whom, and what is said on closing. For the post author. */
export function ThreadSettings({
    post,
    settings,
    open,
    onClose,
    onSaved,
}: {
    post: string;
    settings: DiscussionSettings;
    open: boolean;
    onClose: () => void;
    onSaved: () => void;
}) {
    const t = useT();

    return (
        <Dialog open={open} title={t('comments.settings')} icon="settings" onClose={onClose}>
            <SettingsForm post={post} settings={settings} onSaved={onSaved} />
        </Dialog>
    );
}

function SettingsForm({
    post,
    settings,
    onSaved,
}: {
    post: string;
    settings: DiscussionSettings;
    onSaved: () => void;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const [opens, setOpens] = useState(() => wall(settings.opensAt));
    const [closes, setCloses] = useState(() => wall(settings.closesAt));
    const [note, setNote] = useState(settings.note ?? '');
    const [policy, setPolicy] = useState(settings.policy);
    const [multiple, setMultiple] = useState(settings.multiple);
    const [busy, setBusy] = useState(false);
    const when = [
        ['comments.opens', opens, setOpens, 'opens'],
        ['comments.closes', closes, setCloses, 'closes'],
    ] as const;

    return (
        <Form
            title={t('comments.settings_form')}
            level={3}
            intro={<p className="muted">{t('comments.settings_intro')}</p>}
            onSubmit={() =>
                router.patch(
                    `/posts/${post}/thread-settings`,
                    {
                        opens_date: opens.date,
                        opens_time: opens.time,
                        closes_date: closes.date,
                        closes_time: closes.time,
                        opens_zone: opens.zone,
                        closes_zone: closes.zone,
                        note,
                        policy,
                        multiple,
                    },
                    {
                        preserveScroll: true,
                        preserveState: true,
                        only: ['thread'],
                        onStart: () => setBusy(true),
                        onFinish: () => setBusy(false),
                        onSuccess: onSaved,
                    },
                )
            }
        >
            {when.map(([label, value, change, name]) => (
                <fieldset key={name} className="form-stack">
                    <legend className="label">{t(label)}</legend>
                    <MomentFields
                        value={value}
                        onChange={change}
                        errors={{ date: errors[`${name}_date`], zone: errors[`${name}_zone`] }}
                    />
                    {(value.date || value.time) && (
                        <Button type="button" variant="link" icon="clear" onClick={() => change(wall(null))}>
                            {t('comments.no_time')}
                        </Button>
                    )}
                </fieldset>
            ))}
            <TextArea
                label={t('comments.closing_note')}
                icon="about"
                value={note}
                error={errors.note}
                onChange={(event) => setNote(event.target.value)}
            />
            <RadioGroup
                label={t('comments.who_replies')}
                name="policy"
                value={policy}
                options={[
                    { value: 'everyone', label: t('comments.policy_everyone'), icon: 'everyone' },
                    { value: 'mentioned', label: t('comments.policy_mentioned'), icon: 'at' },
                ]}
                onChange={(value) => setPolicy(value as DiscussionSettings['policy'])}
                error={errors.policy}
            />
            <Checkbox
                label={t('comments.multiple')}
                icon="react"
                checked={multiple}
                onChange={(event) => setMultiple(event.target.checked)}
            />
            <ErrorText>{errors.open_root}</ErrorText>
            <Button icon="save" busy={busy}>
                {t('common.save')}
            </Button>
        </Form>
    );
}
