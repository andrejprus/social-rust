import { router, useForm } from '@inertiajs/react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { FilePicker } from '../FilePicker';
import { Form } from '../Form';
import { Skeleton } from '../Loading';
import { Button, Field } from '../ui';
import type { CoverPicture } from './sets';

/** The owner's own picture for a set, always with words for those who cannot see it. */
export function SetPicture({ set, picture }: { set: number; picture: CoverPicture | null }) {
    const t = useT();
    const action = useAction<'remove'>();
    const form = useForm<{ image: File | null; alt: string }>({ image: null, alt: picture?.alt ?? '' });
    const at = `/feed/sets/${set}/cover`;

    return (
        <section className="card-body form-stack">
            <Form
                title={t('feedsets.picture_title')}
                icon="photo"
                intro={<p className="muted">{t('feedsets.picture_text')}</p>}
                onSubmit={() => {
                    if (form.data.image) {
                        form.post(at, {
                            forceFormData: true,
                            preserveScroll: true,
                            onSuccess: () => form.setData('image', null),
                        });
                    }
                }}
            >
                {picture && <img src={picture.url} alt={picture.alt} className="set-picture" />}
                <FilePicker
                    label={t('feedsets.picture')}
                    accept="image/png,image/jpeg,image/webp"
                    maxBytes={8 * 1024 * 1024}
                    value={form.data.image}
                    onChange={(file) => form.setData('image', file)}
                    error={form.errors.image}
                    preview
                />
                <Field
                    label={t('link_card.alt')}
                    name="alt"
                    icon="edit"
                    value={form.data.alt}
                    maxLength={300}
                    required
                    onChange={(event) => form.setData('alt', event.target.value)}
                    error={form.errors.alt}
                />
                <Button icon="done" busy={form.processing} disabled={!form.data.image || form.data.alt.trim() === ''}>
                    {t('feedsets.picture_save')}
                </Button>
            </Form>
            {form.processing && <Skeleton shape="list" />}
            {picture && (
                <Button
                    type="button"
                    variant="secondary"
                    icon="clear"
                    busy={action.running === 'remove'}
                    onClick={() => router.delete(at, action.track('remove', { preserveScroll: true }))}
                >
                    {t('feedsets.picture_remove')}
                </Button>
            )}
        </section>
    );
}
