import { useForm } from '@inertiajs/react';

import { useT } from '../lib/i18n';
import type { PersonSummary } from '../types';
import { FormCard } from './Form';
import { PickList } from './PickList';
import { Button, ErrorText, Field, TextArea } from './ui';

/** Makes a starter set, or changes one's own. */
export function SetForm({
    title,
    url,
    method,
    initial,
    candidates,
}: {
    title: string;
    url: string;
    method: 'post' | 'put';
    initial: { name: string; description: string; authors: number[] };
    candidates: PersonSummary[];
}) {
    const t = useT();
    const form = useForm(initial);

    return (
        <FormCard
            title={title}
            intro={<p className="muted">{t('sets.form_intro')}</p>}
            onSubmit={() =>
                form[method](url, {
                    preserveScroll: true,
                    onSuccess: () => {
                        if (method === 'post') form.reset();
                    },
                })
            }
        >
            <Field
                label={t('sets.name')}
                name="name"
                icon="edit"
                autoComplete="off"
                maxLength={80}
                value={form.data.name}
                onChange={(event) => form.setData('name', event.target.value)}
                error={form.errors.name}
            />
            <TextArea
                label={t('sets.description')}
                name="description"
                icon="about"
                maxLength={300}
                value={form.data.description}
                onChange={(event) => form.setData('description', event.target.value)}
                error={form.errors.description}
            />
            {candidates.length === 0 ? (
                <p className="muted">{t('sets.no_candidates')}</p>
            ) : (
                <PickList
                    label={t('sets.authors')}
                    people={candidates}
                    selected={form.data.authors}
                    onChange={(authors) => form.setData('authors', authors)}
                />
            )}
            <ErrorText>{form.errors.authors}</ErrorText>
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}
