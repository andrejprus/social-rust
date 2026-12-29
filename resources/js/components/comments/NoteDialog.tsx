import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useT, type Key } from '../../lib/i18n';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { Button, TextArea } from '../ui';

/** A note on a reply: an editorial one, or a reason added by its writer. */
export interface Noting {
    comment: number;
    kind: 'editorial' | 'justification';
    note: string;
}

const words: Record<Noting['kind'], { title: Key; label: Key }> = {
    editorial: { title: 'comments.editorial_title', label: 'comments.editorial_label' },
    justification: { title: 'comments.justify_title', label: 'comments.justify_label' },
};

export function NoteDialog({
    noting,
    onClose,
    onSaved,
}: {
    noting: Noting | null;
    onClose: () => void;
    onSaved: () => void;
}) {
    const t = useT();

    return (
        <Dialog open={noting !== null} title={noting ? t(words[noting.kind].title) : ''} icon="edit" onClose={onClose}>
            {noting && <NoteForm noting={noting} onSaved={onSaved} />}
        </Dialog>
    );
}

function NoteForm({ noting, onSaved }: { noting: Noting; onSaved: () => void }) {
    const t = useT();
    const { errors } = usePage().props;
    const [note, setNote] = useState(noting.note);
    const [busy, setBusy] = useState(false);
    const options = {
        preserveScroll: true,
        preserveState: true,
        only: ['thread'],
        onStart: () => setBusy(true),
        onFinish: () => setBusy(false),
        onSuccess: onSaved,
    };
    const address = `/comments/${noting.comment}`;

    return (
        <Form
            title={t(words[noting.kind].label)}
            level={3}
            onSubmit={() => {
                if (noting.kind === 'editorial') router.put(`${address}/editorial-note`, { note }, options);
                else router.post(`${address}/justifications`, { note }, options);
            }}
        >
            <TextArea
                label={t(words[noting.kind].label)}
                icon="edit"
                value={note}
                error={errors.note ?? errors.comment}
                autoFocus
                onChange={(event) => setNote(event.target.value)}
            />
            <Button icon="save" busy={busy}>
                {t('common.save')}
            </Button>
        </Form>
    );
}
