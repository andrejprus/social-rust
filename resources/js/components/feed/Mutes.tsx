import { router, useForm } from '@inertiajs/react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { RadioGroup } from '../Choice';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { Select } from '../Select';
import { Button, ErrorText, Field } from '../ui';
import { When } from '../When';
import { muteTabs, type MuteTab, type MuteTarget, type Quiet } from './sources';
import { tabIcons } from './types';

export const muteTabLabel = (tab: MuteTab): Key => (tab === 'every' ? 'feed.every_tab' : `feed.tab_${tab}`);

/** The mutes of one source, each with the way to end or to lengthen it. */
export function MuteList({ mutes, name }: { mutes: Quiet[]; name: string }) {
    const t = useT();
    const action = useAction<string>();

    if (mutes.length === 0) return null;

    return (
        <ul className="form-stack">
            {mutes.map((mute) => {
                const tab = t(muteTabLabel(mute.tab));

                return (
                    <li key={mute.id} className="flex flex-wrap items-center gap-2">
                        <p className="status status-quiet">
                            <AppIcon name="hide" />
                            {mute.until ? (
                                <When text="feed.hidden_until" at={mute.until} />
                            ) : (
                                t('feed.hidden_until_resumed')
                            )}
                            {` (${tab})`}
                        </p>
                        {mute.reason && (
                            <p className="muted break-words">{t('feed.your_note', { note: mute.reason })}</p>
                        )}
                        <Button
                            type="button"
                            variant="secondary"
                            icon="reveal"
                            busy={action.running === `resume-${mute.id}`}
                            aria-label={t('feed.show_again_label', { name, tab })}
                            onClick={() =>
                                router.delete(
                                    `/feed/mutes/${mute.id}`,
                                    action.track(`resume-${mute.id}`, { preserveScroll: true }),
                                )
                            }
                        >
                            {t('feed.show_again')}
                        </Button>
                        {mute.until && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="clock"
                                busy={action.running === `extend-${mute.id}`}
                                aria-label={t('feed.extend_label', { name, tab })}
                                onClick={() =>
                                    router.put(
                                        `/feed/mutes/${mute.id}`,
                                        {},
                                        action.track(`extend-${mute.id}`, { preserveScroll: true }),
                                    )
                                }
                            >
                                {t('feed.extend')}
                            </Button>
                        )}
                    </li>
                );
            })}
        </ul>
    );
}

/** Asks how long and from which feed a source is to stay out. Only its reader ever knows. */
export function MuteDialog({ target, onClose }: { target: MuteTarget | null; onClose: () => void }) {
    const t = useT();

    return (
        <Dialog open={target !== null} title={t('feed.hide_title')} icon="hide" onClose={onClose}>
            {target && <MuteForm target={target} onClose={onClose} />}
        </Dialog>
    );
}

function MuteForm({ target, onClose }: { target: MuteTarget; onClose: () => void }) {
    const t = useT();
    const form = useForm({ kind: target.kind, key: target.key, tab: 'every', length: 'month', reason: '' });
    const errors = form.errors as Partial<Record<keyof typeof form.data, string>>;

    return (
        <Form
            title={t('feed.hide_source', { name: target.name })}
            level={3}
            intro={<p className="muted">{t('feed.hide_text')}</p>}
            onSubmit={() => form.post('/feed/mutes', { preserveScroll: true, onSuccess: onClose })}
        >
            <Select
                label={t('feed.hide_where')}
                name="tab"
                icon="list"
                value={form.data.tab}
                options={muteTabs.map((tab) => ({
                    value: tab,
                    label: t(muteTabLabel(tab)),
                    icon: tab === 'every' ? 'everyone' : tabIcons[tab],
                }))}
                onChange={(tab) => form.setData('tab', tab)}
                error={errors.tab}
            />
            <RadioGroup
                label={t('feed.hide_for')}
                name="length"
                value={form.data.length}
                options={[
                    { value: 'month', label: t('feed.for_month'), icon: 'calendar' },
                    { value: 'always', label: t('feed.until_resumed'), icon: 'hide' },
                ]}
                onChange={(length) => form.setData('length', length)}
                error={errors.length}
            />
            <Field
                label={t('feed.note')}
                name="reason"
                icon="edit"
                maxLength={200}
                value={form.data.reason}
                onChange={(event) => form.setData('reason', event.target.value)}
                error={errors.reason}
            />
            <ErrorText>{errors.key ?? errors.kind}</ErrorText>
            <div className="flex flex-wrap justify-end gap-2">
                <Button type="button" variant="secondary" icon="clear" onClick={onClose}>
                    {t('common.cancel')}
                </Button>
                <Button icon="hide" busy={form.processing}>
                    {t('feed.hide')}
                </Button>
            </div>
        </Form>
    );
}
