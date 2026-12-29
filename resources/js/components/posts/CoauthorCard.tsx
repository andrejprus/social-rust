import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import type { PersonSummary } from '../../types';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { AppIcon, type IconName } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Form } from '../Form';
import { Select } from '../Select';
import { Avatar, Button, ErrorText } from '../ui';

export type CoauthorState = 'invited' | 'approved' | 'outdated' | 'declined';

export interface Signing {
    people: { person: PersonSummary; state: CoauthorState }[];
    mine: CoauthorState | null;
    me: number;
    /** The post is not out yet: people can be asked and can answer. */
    open: boolean;
    /** Published and changed since: the co-author is asked once more. */
    again?: boolean;
    candidates: PersonSummary[];
    version: number;
    /** What an approval from this page covers. */
    mark: string;
}

export const coauthorIcons: Record<CoauthorState, IconName> = {
    invited: 'pending',
    approved: 'done',
    outdated: 'history',
    declined: 'clear',
};

/** Who signs a post with its author, and what each of them answered. */
export function CoauthorCard({ post, own, signing }: { post: string; own: boolean; signing: Signing }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'invite' | 'approve' | 'decline' | 'remove'>();
    const [person, setPerson] = useState('');
    const [leaving, setLeaving] = useState<number | null>(null);
    const free = signing.candidates.filter((it) => !signing.people.some((signer) => signer.person.id === it.id));

    return (
        <section className="card-body form-stack" aria-label={t('coauthors.title')}>
            <h2 className="label-icon">
                <AppIcon name="friends" />
                {t('coauthors.title')}
            </h2>
            {signing.people.length === 0 ? (
                <p className="muted">{t('coauthors.none')}</p>
            ) : (
                <ul className="rows">
                    {signing.people.map(({ person: signer, state }) => (
                        <li key={signer.id} className="row flex-wrap">
                            <Avatar user={signer} className="avatar-small" />
                            <Link href={`/u/${signer.handle}`} className="link min-w-0 flex-1 break-words">
                                {signer.name}
                            </Link>
                            <span className="status status-quiet">
                                <AppIcon name={coauthorIcons[state]} />
                                {t(`coauthors.${state}`)}
                            </span>
                            {(own || signer.id === signing.me) && (
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    onClick={() => setLeaving(signer.id)}
                                >
                                    {t(own ? 'coauthors.remove' : 'coauthors.leave')}
                                </Button>
                            )}
                        </li>
                    ))}
                </ul>
            )}

            {!own && (signing.open || signing.again) && signing.mine !== null && (
                <div className="form-stack">
                    <p className="muted">{t(signing.again ? 'coauthors.asked_again' : 'coauthors.asked')}</p>
                    <div className="flex flex-wrap gap-2">
                        {signing.mine !== 'approved' && (
                            <Button
                                type="button"
                                icon="done"
                                busy={action.running === 'approve'}
                                onClick={() =>
                                    router.post(
                                        `/posts/${post}/approval`,
                                        { version: signing.version, mark: signing.mark },
                                        action.track('approve', { preserveScroll: true }),
                                    )
                                }
                            >
                                {t('coauthors.approve')}
                            </Button>
                        )}
                        {signing.mine !== 'declined' && (
                            <Button
                                type="button"
                                variant="secondary"
                                icon="clear"
                                busy={action.running === 'decline'}
                                onClick={() =>
                                    router.delete(
                                        `/posts/${post}/approval`,
                                        action.track('decline', { preserveScroll: true }),
                                    )
                                }
                            >
                                {t('coauthors.decline')}
                            </Button>
                        )}
                    </div>
                    <ErrorText>{errors.approval}</ErrorText>
                </div>
            )}

            {own && signing.open && (
                <Form
                    title={t('coauthors.invite_title')}
                    icon="create"
                    level={3}
                    onSubmit={() =>
                        router.post(
                            `/posts/${post}/coauthors`,
                            { user: Number(person) },
                            action.track('invite', {
                                preserveScroll: true,
                                preserveState: true,
                                onSuccess: () => setPerson(''),
                            }),
                        )
                    }
                >
                    {free.length === 0 ? (
                        <p className="muted">{t('coauthors.no_friends')}</p>
                    ) : (
                        <>
                            <Select
                                label={t('coauthors.friend')}
                                icon="user"
                                value={person}
                                options={free.map((it) => ({ value: String(it.id), label: it.name, icon: 'user' }))}
                                onChange={setPerson}
                                error={errors.user}
                            />
                            <Button icon="create" busy={action.running === 'invite'} disabled={person === ''}>
                                {t('coauthors.invite')}
                            </Button>
                        </>
                    )}
                    <p className="muted">{t('coauthors.invite_text')}</p>
                </Form>
            )}

            <ConfirmDialog
                open={leaving !== null}
                title={t('coauthors.remove_title')}
                text={t('coauthors.remove_text')}
                confirmLabel={t(own ? 'coauthors.remove' : 'coauthors.leave')}
                icon="clear"
                busy={action.running === 'remove'}
                onConfirm={() =>
                    router.delete(
                        `/posts/${post}/coauthors/${leaving}`,
                        action.track('remove', { preserveScroll: true, onFinish: () => setLeaving(null) }),
                    )
                }
                onClose={() => setLeaving(null)}
            />
        </section>
    );
}
