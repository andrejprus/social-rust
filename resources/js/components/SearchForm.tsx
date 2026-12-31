import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useT } from '../lib/i18n';
import { Form } from './Form';
import { Button, Field } from './ui';

export const SEARCH_MAX = 100;

/** The search of the whole portal, in the header and on its own screen. */
export function SearchForm({ initial = '' }: { initial?: string }) {
    const t = useT();
    const { name } = usePage().props;
    const [words, setWords] = useState(initial);
    const [busy, setBusy] = useState(false);

    return (
        <Form
            title={t('search.title', { name })}
            icon="search"
            role="search"
            method="get"
            action="/search"
            onSubmit={() =>
                router.get('/search', words.trim() ? { q: words.trim() } : {}, {
                    onStart: () => setBusy(true),
                    onFinish: () => setBusy(false),
                })
            }
        >
            <Field
                label={t('search.label')}
                icon="search"
                type="search"
                name="q"
                autoComplete="off"
                enterKeyHint="search"
                maxLength={SEARCH_MAX}
                data-autofocus
                value={words}
                onChange={(event) => setWords(event.target.value)}
            />
            <Button icon="search" busy={busy}>
                {t('search.submit')}
            </Button>
        </Form>
    );
}
