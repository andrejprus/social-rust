import { Link, router, useForm, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { CopyLink } from '../../components/CopyLink';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { PersonRow } from '../../components/PersonRow';
import { Button, ErrorText } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';
import { channelIcons, stateIcons, type InvitationRow } from './Index';

interface Props {
    invitation: InvitationRow;
    senderName: string;
    link: string | null;
    qrCode: string | null;
    preview: { subject: string; body: string; digest: string } | null;
    asked: boolean;
    mail: boolean;
    guests: PersonSummary[];
}

export default function Invitation({ invitation, senderName, link, qrCode, preview, asked, mail, guests }: Props) {
    const t = useT();
    const action = useAction<'replace' | 'revoke'>();
    const errors = usePage().props.errors;
    const [asking, setAsking] = useState<'replace' | 'revoke' | null>(null);
    const send = useForm({ digest: '' });
    const base = `/invitations/${invitation.id}`;
    const open = invitation.state === 'draft' || invitation.state === 'waiting';

    const confirmed = () => {
        const which = asking!;
        setAsking(null);
        const options = action.track(which, { preserveScroll: true });
        if (which === 'revoke') router.delete(base, options);
        else router.post(`${base}/replacement`, {}, options);
    };

    return (
        <>
            <p>
                <Link href="/invitations" className="link label-icon">
                    <AppIcon name="back" />
                    {t('invite.back')}
                </Link>
            </p>
            <section className="card-body form-stack" aria-labelledby="invitation">
                <h2 id="invitation" className="title-card label-icon">
                    <AppIcon name={channelIcons[invitation.channel]} />
                    {invitation.email ?? invitation.domain ?? t('invite.channel_link')}
                </h2>
                <p className="label-icon">
                    <AppIcon name={stateIcons[invitation.state]} />
                    {t(`invite.state.${invitation.state}`)}
                </p>
                <p className="muted">
                    <When text="invite.valid_until" at={invitation.expiresAt} time />
                </p>
                {invitation.maxUses > 1 && (
                    <p className="muted">{t('invite.used_of', { used: invitation.uses, max: invitation.maxUses })}</p>
                )}
                {invitation.greeting && <p className="break-words whitespace-pre-line">{invitation.greeting}</p>}
                {invitation.renewalAsked && <p role="status">{t('invite.renewal_asked')}</p>}
                <ErrorText>{errors.invitation}</ErrorText>
                <div className="flex flex-wrap gap-2">
                    {(open || invitation.state === 'expired') && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            busy={action.running === 'replace'}
                            onClick={() => setAsking('replace')}
                        >
                            {t('invite.replace')}
                        </Button>
                    )}
                    {invitation.state !== 'revoked' && invitation.state !== 'used' && (
                        <Button
                            type="button"
                            variant="danger"
                            icon="forbidden"
                            busy={action.running === 'revoke'}
                            onClick={() => setAsking('revoke')}
                        >
                            {t('invite.revoke')}
                        </Button>
                    )}
                </div>
            </section>

            {link && (
                <section className="card-body form-stack" aria-labelledby="link">
                    <h2 id="link" className="title-card label-icon">
                        <AppIcon name="link" />
                        {t('invite.link')}
                    </h2>
                    <p className="break-all">{link}</p>
                    <p className="muted">{t('invite.link_hint')}</p>
                    <CopyLink path={link} />
                </section>
            )}

            {link && qrCode && (
                <section className="card-body form-stack" aria-labelledby="postcard">
                    <h2 id="postcard" className="title-card label-icon">
                        <AppIcon name="code" />
                        {t('invite.postcard')}
                    </h2>
                    <div className="postcard">
                        <p className="title-card">{t('invite.postcard_text', { name: senderName })}</p>
                        {invitation.greeting && <p className="whitespace-pre-line">{invitation.greeting}</p>}
                        <img
                            src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(qrCode)}`}
                            alt={t('invite.qr_label')}
                            width={240}
                            height={240}
                            className="postcard-code"
                        />
                        <p>{t('invite.postcard_scan')}</p>
                        <p className="break-all">{link}</p>
                        <p>
                            <When text="invite.valid_until" at={invitation.expiresAt} time />
                        </p>
                    </div>
                    <Button type="button" variant="secondary" icon="print" onClick={() => window.print()}>
                        {t('invite.print')}
                    </Button>
                </section>
            )}

            {preview && (
                <FormCard
                    title={t('invite.preview')}
                    icon="mail"
                    intro={
                        <>
                            <dl className="form-stack">
                                <div>
                                    <dt className="muted">{t('invite.preview_subject')}</dt>
                                    <dd className="break-words">{preview.subject}</dd>
                                </div>
                            </dl>
                            <p className="break-words whitespace-pre-line">{preview.body}</p>
                            <p className="muted">{t(mail ? 'invite.send_note' : 'invite.mail_off')}</p>
                        </>
                    }
                    onSubmit={() => {
                        send.transform(() => ({ digest: preview.digest }));
                        send.post(`${base}/mail`, { preserveScroll: true });
                    }}
                >
                    <ErrorText>{send.errors.digest}</ErrorText>
                    {mail && (
                        <Button icon="send" busy={send.processing}>
                            {t(asked ? 'invite.send_again' : 'invite.send')}
                        </Button>
                    )}
                </FormCard>
            )}

            {guests.length > 0 && (
                <section className="card-body form-stack" aria-labelledby="guests">
                    <h2 id="guests" className="title-card label-icon">
                        <AppIcon name="friends" />
                        {t('invite.guests')}
                    </h2>
                    <p className="muted">{t('invite.guests_note')}</p>
                    <ul className="rows">
                        {guests.map((person) => (
                            <PersonRow key={person.id} person={person} />
                        ))}
                    </ul>
                </section>
            )}

            <ConfirmDialog
                open={asking !== null}
                title={t(asking === 'replace' ? 'invite.replace_title' : 'invite.revoke_title')}
                text={t(asking === 'replace' ? 'invite.replace_text' : 'invite.revoke_text')}
                confirmLabel={t(asking === 'replace' ? 'invite.replace' : 'invite.revoke')}
                icon={asking === 'replace' ? 'refresh' : 'forbidden'}
                onClose={() => setAsking(null)}
                onConfirm={confirmed}
            />
        </>
    );
}

Invitation.layout = inApp((_: Props, t) => ({ title: t('invite.detail') }));
