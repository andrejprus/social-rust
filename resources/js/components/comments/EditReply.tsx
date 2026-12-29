import { router, useRemember } from '@inertiajs/react';
import { useState } from 'react';

import { useT } from '../../lib/i18n';
import { Form } from '../Form';
import { Button, ErrorText, Field, TextArea } from '../ui';
import type { ReplyView } from './types';

/** Changing the words of one's own reply, with why if it is worth saying. */
export function EditReply({ reply, onClose, onDone }: { reply: ReplyView; onClose: () => void; onDone: () => void }) {
    const t = useT();
    // What was typed and not saved comes back with the page; giving it up forgets it.
    const key = `edit:${reply.id}:${reply.version}`;
    const written = { body: reply.source ?? reply.body, note: reply.note ?? '' };
    const [{ body, note }, setWords] = useRemember(written, key);
    const setBody = (body: string) => setWords((words) => ({ ...words, body }));
    const setNote = (note: string) => setWords((words) => ({ ...words, note }));
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [busy, setBusy] = useState(false);

    return (
        <div className="composer card-body form-stack">
            <Form
                title={t('comments.edit')}
                icon="edit"
                level={3}
                onSubmit={() => {
                    setBusy(true);
                    router.patch(
                        `/comments/${reply.id}`,
                        { body, note, version: reply.version },
                        {
                            preserveScroll: true,
                            preserveState: true,
                            // As when writing: a refusal must leave the form where it is.
                            only: ['thread'],
                            onSuccess: onDone,
                            onError: setErrors,
                            onFinish: () => setBusy(false),
                        },
                    );
                }}
            >
                <TextArea
                    label={t('comments.body')}
                    icon="messages"
                    value={body}
                    autoFocus
                    error={errors.body}
                    onChange={(event) => setBody(event.target.value)}
                />
                <Field
                    label={t('comments.note_label')}
                    icon="about"
                    value={note}
                    maxLength={200}
                    error={errors.note}
                    onChange={(event) => setNote(event.target.value)}
                />
                <ErrorText>{errors.version}</ErrorText>
                <div className="flex flex-wrap gap-2">
                    <Button icon="save" busy={busy}>
                        {t('comments.edit_save')}
                    </Button>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="clear"
                        onClick={() => {
                            router.remember(written, key);
                            onClose();
                        }}
                    >
                        {t('common.cancel')}
                    </Button>
                </div>
            </Form>
        </div>
    );
}
