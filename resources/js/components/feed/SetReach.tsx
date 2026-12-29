import { useForm } from '@inertiajs/react';

import { useT } from '../../lib/i18n';
import { Switch } from '../Choice';
import { DatePicker } from '../DatePicker';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { Select } from '../Select';
import { Button, ErrorText } from '../ui';
import type { SetCard } from './sets';

/** The day after `today`, both `YYYY-MM-DD`. */
const after = (today: string) => new Date(Date.parse(`${today}T12:00:00Z`) + 86_400_000).toISOString().slice(0, 10);

/** The key, the place on the home screen and the season of one set. */
export function SetReach({ set, today, onClose }: { set: SetCard | null; today: string; onClose: () => void }) {
    const t = useT();

    return (
        <Dialog open={set !== null} title={t('feedsets.reach')} icon="settings" onClose={onClose}>
            {set && <Reach key={set.id} set={set} today={today} onDone={onClose} />}
        </Dialog>
    );
}

function Reach({ set, today, onDone }: { set: SetCard; today: string; onDone: () => void }) {
    const t = useT();
    const form = useForm({
        hotkey: set.hotkey === null ? '' : String(set.hotkey),
        on_home: set.onHome,
        starts_home: set.startsHome,
        hidden_until: set.hidden ? (set.hiddenUntil ?? '') : '',
    });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <Form
            title={t('feedsets.reach_title', { name: set.name })}
            level={3}
            onSubmit={() => {
                form.transform((data) => ({ ...data, hotkey: data.hotkey === '' ? null : Number(data.hotkey) }));
                form.put(`/feed/sets/${set.id}/menu`, {
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: onDone,
                });
            }}
        >
            <Select
                label={t('feedsets.hotkey')}
                icon="key"
                value={form.data.hotkey}
                options={[
                    { value: '', label: t('feedsets.hotkey_none'), icon: 'clear' },
                    ...[1, 2, 3, 4, 5, 6, 7, 8, 9].map((key) => ({
                        value: String(key),
                        label: t('feedsets.hotkey_key', { key }),
                        icon: 'key' as const,
                    })),
                ]}
                onChange={(hotkey) => form.setData('hotkey', hotkey)}
                error={errors.hotkey}
            />
            <p className="muted">{t('feedsets.hotkey_hint')}</p>
            <Switch
                label={t('feedsets.on_home')}
                checked={form.data.on_home || form.data.starts_home}
                disabled={form.data.starts_home}
                onChange={(event) => form.setData('on_home', event.target.checked)}
            />
            <Switch
                label={t('feedsets.starts_home')}
                checked={form.data.starts_home}
                onChange={(event) => form.setData('starts_home', event.target.checked)}
            />
            <DatePicker
                label={t('feedsets.until')}
                icon="calendar"
                value={form.data.hidden_until}
                min={after(today)}
                max="2100-12-31"
                onChange={(day) => form.setData('hidden_until', day)}
                error={errors.hidden_until}
            />
            <ErrorText>{errors.limit}</ErrorText>
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </Form>
    );
}
