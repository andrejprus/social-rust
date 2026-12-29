import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { parseDate } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { RadioGroup } from '../Choice';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { Select } from '../Select';
import { Button, ErrorText } from '../ui';
import { When } from '../When';
import { deviceZone, MomentFields, type Wall } from './MomentFields';
import { validTime } from './zones';

export interface Ending {
    at: string | null;
    soon: boolean;
    ended: boolean;
    replacement: string | null;
    options: { id: string; excerpt: string }[];
}

/** Until when a post is shown, and where readers go afterwards. */
export function ExpiryCard({ post, ending }: { post: string; ending: Ending }) {
    const t = useT();
    const action = useAction<'keep'>();
    const [open, setOpen] = useState(false);

    return (
        <div className="form-stack">
            {ending.at && (
                <p className={ending.ended || ending.soon ? 'status status-warn' : 'label-icon'}>
                    <AppIcon name="clock" />
                    <span>
                        <When text={ending.ended ? 'expiry.ended_on' : 'expiry.ends_on'} at={ending.at} time />
                    </span>
                </p>
            )}
            {ending.soon && <p className="muted">{t('expiry.soon')}</p>}
            <div className="flex flex-wrap gap-2">
                <Button type="button" variant="secondary" icon="clock" onClick={() => setOpen(true)}>
                    {t(ending.at ? 'expiry.change' : 'expiry.set')}
                </Button>
                {ending.at && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="undo"
                        busy={action.running === 'keep'}
                        onClick={() =>
                            router.delete(`/posts/${post}/expiry`, action.track('keep', { preserveScroll: true }))
                        }
                    >
                        {t('expiry.cancel')}
                    </Button>
                )}
            </div>
            <Dialog open={open} title={t('expiry.title')} icon="clock" onClose={() => setOpen(false)}>
                <ExpiryForm post={post} ending={ending} onDone={() => setOpen(false)} />
            </Dialog>
        </div>
    );
}

function ExpiryForm({ post, ending, onDone }: { post: string; ending: Ending; onDone: () => void }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'end'>();
    const [when, setWhen] = useState<Wall>({ date: '', time: '', zone: deviceZone() });
    const [fold, setFold] = useState('');
    const [replacement, setReplacement] = useState(ending.replacement ?? '');
    const ready = parseDate(when.date) !== null && validTime(when.time);

    return (
        <Form
            title={t('expiry.form')}
            level={3}
            onSubmit={() =>
                router.put(
                    `/posts/${post}/expiry`,
                    { ...when, fold: fold || null, replacement: replacement || null },
                    action.track('end', { preserveScroll: true, preserveState: true, onSuccess: onDone }),
                )
            }
        >
            <MomentFields value={when} onChange={setWhen} errors={errors} />
            {(fold !== '' || errors.fold) && (
                <RadioGroup
                    label={t('schedule.twice')}
                    name="expiry-fold"
                    value={fold}
                    options={[
                        { value: 'earlier', label: t('expiry.fold_earlier'), icon: 'clock' },
                        { value: 'later', label: t('expiry.fold_later'), icon: 'clock' },
                    ]}
                    onChange={setFold}
                    error={errors.fold}
                />
            )}
            <Select
                label={t('expiry.replacement')}
                icon="posts"
                value={replacement}
                options={[
                    { value: '', label: t('expiry.no_replacement'), icon: 'empty' },
                    ...ending.options.map((option) => ({
                        value: option.id,
                        label: option.excerpt || t('posts.no_words'),
                        icon: 'posts' as const,
                    })),
                ]}
                onChange={setReplacement}
                error={errors.replacement}
            />
            <p className="muted">{t('expiry.replacement_text')}</p>
            <ErrorText>{errors.version}</ErrorText>
            <Button icon="clock" busy={action.running === 'end'} disabled={!ready}>
                {t('expiry.save')}
            </Button>
        </Form>
    );
}
