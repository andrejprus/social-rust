import { Link, router, useForm, usePage } from '@inertiajs/react';
import type { SharedPageProps } from '@inertiajs/core';
import { useState } from 'react';

import { AppIcon } from '../components/AppIcon';
import { Checkbox } from '../components/Choice';
import { ConfirmDialog } from '../components/Dialog';
import { Form } from '../components/Form';
import { Avatar, Button, buttonClass, ErrorText } from '../components/ui';
import { When } from '../components/When';
import { useAction } from '../lib/action';
import { translator, useT } from '../lib/i18n';
import AppLayout from '../layouts/AppLayout';
import GuestLayout from '../layouts/GuestLayout';

interface Sender {
    name: string;
    avatarUrl: string | null;
    bio: string | null;
    greeting: string | null;
    locale: string;
    expiresAt: string;
    domain: string | null;
    forAddress: boolean;
    shared: boolean;
}

interface Props {
    state: 'usable' | 'expired' | 'gone';
    invitation: Sender | null;
    viewer: { onboarded: boolean; refusal: string | null } | null;
    renewalAsked: boolean;
}

export default function Invitation({ state, invitation, viewer, renewalAsked }: Props) {
    const t = useT();
    const action = useAction<'decline' | 'opt-out' | 'renewal'>();
    const errors = usePage().props.errors;
    const accept = useForm({ contact: false });
    const [stopping, setStopping] = useState(false);

    if (state === 'gone' || !invitation) {
        return (
            <section className="card-body form-stack">
                <h1 className="title-page">{t('invite.gone_title')}</h1>
                <p>{t('invite.gone')}</p>
                <Link href={viewer ? '/feed' : '/register'} className="link">
                    {t(viewer ? 'nav.home' : 'invite.landing_register')}
                </Link>
            </section>
        );
    }

    const refusal = viewer?.refusal;

    return (
        <section className="card-body form-stack" aria-labelledby="invited">
            <h1 id="invited" className="title-page">
                {t('invite.landing_title')}
            </h1>
            <div className="row">
                <Avatar user={invitation} />
                <div className="min-w-0 flex-1">
                    <p className="font-semibold break-words">{t('invite.landing_from', { name: invitation.name })}</p>
                    {invitation.bio && <p className="muted break-words">{invitation.bio}</p>}
                </div>
            </div>
            {invitation.greeting && (
                <p className="break-words whitespace-pre-line" lang={invitation.locale}>
                    {invitation.greeting}
                </p>
            )}
            {state === 'expired' ? (
                <>
                    <h2 className="title-card label-icon">
                        <AppIcon name="clock" />
                        {t('invite.expired_title')}
                    </h2>
                    <p>{t('invite.expired_text', { name: invitation.name })}</p>
                    <ErrorText>{errors.invitation}</ErrorText>
                    {renewalAsked ? (
                        <p role="status">{t('invite.asked_new')}</p>
                    ) : (
                        <Button
                            type="button"
                            icon="refresh"
                            busy={action.running === 'renewal'}
                            onClick={() => router.post('/invitation/renewal', {}, action.track('renewal'))}
                        >
                            {t('invite.ask_new')}
                        </Button>
                    )}
                </>
            ) : (
                <>
                    <p className="muted">
                        <When text="invite.landing_until" at={invitation.expiresAt} time />
                    </p>
                    {invitation.forAddress && <p className="muted">{t('invite.landing_address')}</p>}
                    {invitation.domain && (
                        <p className="muted">{t('invite.landing_domain', { domain: invitation.domain })}</p>
                    )}
                    <ErrorText>{errors.invitation}</ErrorText>
                    {!viewer ? (
                        <div className="flex flex-wrap gap-2">
                            <Link href="/register" className={buttonClass('primary')}>
                                <AppIcon name="user-plus" />
                                {t('invite.landing_register')}
                            </Link>
                            <Link href="/login" className={buttonClass('secondary')}>
                                <AppIcon name="login" />
                                {t('invite.landing_login')}
                            </Link>
                        </div>
                    ) : !viewer.onboarded ? (
                        <>
                            <p>{t('invite.landing_onboarding')}</p>
                            <Link href="/onboarding" className={buttonClass('primary')}>
                                <AppIcon name="list-check" />
                                {t('invite.landing_continue')}
                            </Link>
                        </>
                    ) : refusal ? (
                        <p role="status" className="label-icon">
                            <AppIcon name="forbidden" />
                            {t(refusal === 'unavailable' ? 'invite.gone' : (`invite.refusal.${refusal}` as never))}
                        </p>
                    ) : (
                        <Form
                            title={t('invite.accept')}
                            level={2}
                            onSubmit={() => accept.post('/invitation/acceptance')}
                        >
                            <Checkbox
                                name="contact"
                                label={t('invite.contact', { name: invitation.name })}
                                checked={accept.data.contact}
                                onChange={(event) => accept.setData('contact', event.target.checked)}
                            />
                            <p className="muted">{t('invite.contact_hint')}</p>
                            <Button icon="check" busy={accept.processing}>
                                {t('invite.accept')}
                            </Button>
                        </Form>
                    )}
                    {refusal !== 'yourself' && (
                        <>
                            <p className="muted">{t('invite.decline_hint')}</p>
                            <div className="flex flex-wrap gap-2">
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="clear"
                                    busy={action.running === 'decline'}
                                    onClick={() => router.post('/invitation/decline', {}, action.track('decline'))}
                                >
                                    {t('invite.decline')}
                                </Button>
                                {invitation.forAddress && (
                                    <Button
                                        type="button"
                                        variant="secondary"
                                        icon="forbidden"
                                        busy={action.running === 'opt-out'}
                                        onClick={() => setStopping(true)}
                                    >
                                        {t('invite.opt_out')}
                                    </Button>
                                )}
                            </div>
                        </>
                    )}
                </>
            )}
            <ConfirmDialog
                open={stopping}
                title={t('invite.opt_out_title')}
                text={t('invite.opt_out_text')}
                confirmLabel={t('invite.opt_out')}
                icon="forbidden"
                onClose={() => setStopping(false)}
                onConfirm={() => {
                    setStopping(false);
                    router.post('/invitation/opt-out', {}, action.track('opt-out'));
                }}
            />
        </section>
    );
}

// A signed-in reader keeps their header; a guest gets the focused frame.
Invitation.layout = (props: SharedPageProps) => {
    const title = translator(props.translations, props.locale)('invite.landing_title');

    return props.user ? [AppLayout, { title }] : [GuestLayout, { title, variant: 'focused' }];
};
