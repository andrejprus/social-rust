import { Link, router, useForm } from '@inertiajs/react';
import { useId } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { RadioGroup } from '../../components/Choice';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { FormCard } from '../../components/Form';
import { LiveCheck } from '../../components/LiveCheck';
import { filled, LiveCount } from '../../components/LiveCount';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { Select } from '../../components/Select';
import { Button, buttonClass, EmptyState, ErrorText, Field, TextArea } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { inApp } from '../../layouts/frames';

export type InvitationState = 'draft' | 'waiting' | 'used' | 'expired' | 'revoked';

export interface InvitationRow {
    id: number;
    channel: 'email' | 'link' | 'domain';
    email: string | null;
    domain: string | null;
    greeting: string | null;
    state: InvitationState;
    uses: number;
    maxUses: number;
    createdAt: string;
    expiresAt: string;
    renewalAsked: boolean;
}

export const channelIcons: Record<InvitationRow['channel'], IconName> = {
    email: 'mail',
    link: 'link',
    domain: 'jobs',
};

export const stateIcons: Record<InvitationState, IconName> = {
    draft: 'edit',
    waiting: 'pending',
    used: 'check',
    expired: 'clock',
    revoked: 'forbidden',
};

interface Props {
    invitations: { items: InvitationRow[]; previous: string | null; next: string | null };
    filters: { channel: string; term: string; state: string };
    total: number;
    totals: { invitations: number; opens: number; accepted: number } | null;
    mayInvite: boolean;
    mail: boolean;
    domainUses: number;
    validDays: number[];
    locales: Record<string, string>;
    targets: { id: string; text: string }[];
}

export default function Invitations(props: Props) {
    const { invitations, filters, total, totals } = props;
    const t = useT();
    const id = useId();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');

    const any = { value: '', label: t('privacy.filter_any'), icon: 'list-check' as const };
    const fields: FilterField[] = [
        {
            name: 'channel',
            label: t('invite.filter_channel'),
            icon: 'send',
            options: [
                any,
                { value: 'email', label: t('invite.channel_email'), icon: channelIcons.email },
                { value: 'link', label: t('invite.channel_link'), icon: channelIcons.link },
                { value: 'domain', label: t('invite.channel_domain'), icon: channelIcons.domain },
            ],
        },
        {
            name: 'term',
            label: t('invite.filter_term'),
            icon: 'calendar',
            options: [
                any,
                { value: 'day', label: t('invite.term_day'), icon: 'clock' },
                { value: 'week', label: t('invite.term_week'), icon: 'calendar' },
                { value: 'later', label: t('invite.term_later'), icon: 'calendar' },
                { value: 'over', label: t('invite.term_over'), icon: 'history' },
            ],
        },
        {
            name: 'state',
            label: t('invite.filter_state'),
            icon: 'list-check',
            options: [
                any,
                ...(Object.keys(stateIcons) as InvitationState[]).map((state) => ({
                    value: state,
                    label: t(`invite.state.${state}`),
                    icon: stateIcons[state],
                })),
            ],
        },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/invitations',
            filled(values),
            action.track('list', {
                only: ['invitations', 'filters'],
                preserveScroll: true,
                preserveState: true,
            }),
        );

    return (
        <>
            {props.mayInvite ? <NewInvitation {...props} /> : <p className="muted">{t('invite.not_allowed')}</p>}
            <section className="card-body form-stack" aria-labelledby={id}>
                <h2 id={id} className="title-card label-icon">
                    <AppIcon name="send" />
                    {t('invite.list')}
                </h2>
                {totals && (
                    <p className="muted">
                        {t('invite.totals', {
                            count: totals.invitations,
                            opens: totals.opens,
                            accepted: totals.accepted,
                        })}
                    </p>
                )}
                <FilterPanel
                    fields={fields}
                    value={filters}
                    busy={action.running === 'list'}
                    status={(values) => <LiveCount url="/invitations/count" values={values} total={total} />}
                    onApply={apply}
                />
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : total === 0 ? (
                    <EmptyState icon="send" title={t('invite.empty_title')} text={t('invite.empty_text')} />
                ) : invitations.items.length === 0 ? (
                    <p className="muted">{t('filter.none')}</p>
                ) : (
                    <ul className="rows">
                        {invitations.items.map((row) => (
                            <Row key={row.id} row={row} />
                        ))}
                    </ul>
                )}
                <Pager
                    label={t('invite.list')}
                    previous={invitations.previous}
                    next={invitations.next}
                    visit={action.track('list')}
                />
            </section>
        </>
    );
}

function Row({ row }: { row: InvitationRow }) {
    const t = useT();
    const name = row.email ?? row.domain ?? t('invite.channel_link');

    return (
        <li className="row flex-wrap">
            <AppIcon name={channelIcons[row.channel]} />
            <div className="min-w-0 flex-1 basis-48">
                <p className="font-semibold break-all">{name}</p>
                <p className="muted label-icon">
                    <AppIcon name={stateIcons[row.state]} size="sm" />
                    {t(`invite.state.${row.state}`)}
                    {row.maxUses > 1 && `, ${t('invite.used_of', { used: row.uses, max: row.maxUses })}`}
                </p>
                <p className="muted">
                    <When text="invite.valid_until" at={row.expiresAt} time />
                </p>
                {row.renewalAsked && <p className="muted">{t('invite.renewal_asked')}</p>}
            </div>
            <Link
                href={`/invitations/${row.id}`}
                className={buttonClass('secondary')}
                aria-label={t('invite.open_label', { name })}
            >
                <AppIcon name="reveal" />
                {t('invite.open')}
            </Link>
        </li>
    );
}

function NewInvitation({ domainUses, validDays, locales, targets, mail }: Props) {
    const t = useT();
    const form = useForm('post', '/invitations', {
        channel: mail ? 'email' : 'link',
        email: '',
        domain: '',
        max_uses: 5,
        greeting: '',
        locale: Object.keys(locales)[0] ?? 'en',
        valid_days: 7,
        target: '',
    });
    const { data, errors } = form;

    return (
        <FormCard
            title={t('invite.new')}
            icon="send"
            intro={<p className="muted">{t(mail ? 'invite.intro' : 'invite.mail_off')}</p>}
            onSubmit={() => form.submit({ preserveScroll: true })}
        >
            <RadioGroup
                label={t('invite.channel')}
                name="channel"
                value={data.channel}
                options={[
                    { value: 'email', label: t('invite.channel_email'), icon: channelIcons.email },
                    { value: 'link', label: t('invite.channel_link'), icon: channelIcons.link },
                    { value: 'domain', label: t('invite.channel_domain'), icon: channelIcons.domain },
                ]}
                onChange={(channel) => form.setData('channel', channel)}
                error={errors.channel}
            />
            {data.channel === 'email' && (
                <>
                    <Field
                        label={t('field.email')}
                        icon="mail"
                        type="email"
                        name="email"
                        autoComplete="off"
                        maxLength={254}
                        value={data.email}
                        onChange={(event) => form.setData('email', event.target.value)}
                        onBlur={() => form.validate('email')}
                        error={errors.email}
                    />
                    <p className="muted">{t('invite.email_hint')}</p>
                </>
            )}
            {data.channel === 'domain' && (
                <>
                    <Field
                        label={t('invite.domain')}
                        icon="jobs"
                        name="domain"
                        maxLength={120}
                        value={data.domain}
                        onChange={(event) => form.setData('domain', event.target.value)}
                        onBlur={() => form.validate('domain')}
                        error={errors.domain}
                    />
                    <p className="muted">{t('invite.domain_hint')}</p>
                    <Field
                        label={t('invite.max_uses')}
                        icon="friends"
                        inputMode="numeric"
                        name="max_uses"
                        value={data.max_uses || ''}
                        onChange={(event) => form.setData('max_uses', Number(event.target.value.replace(/\D/g, '')))}
                        error={errors.max_uses}
                    />
                    <p className="muted">{t('invite.max_uses_hint', { count: domainUses })}</p>
                </>
            )}
            <TextArea
                label={t('invite.greeting')}
                icon="messages"
                name="greeting"
                rows={3}
                maxLength={300}
                value={data.greeting}
                onChange={(event) => form.setData('greeting', event.target.value)}
                onBlur={() => form.validate('greeting')}
                error={errors.greeting}
            />
            <p className="muted">{t('invite.greeting_hint')}</p>
            <Select
                label={t('invite.language')}
                icon="about"
                value={data.locale}
                options={Object.entries(locales).map(([value, label]) => ({ value, label, icon: 'about' }))}
                onChange={(locale) => form.setData('locale', locale)}
                error={errors.locale}
            />
            <Select
                label={t('invite.term')}
                icon="calendar"
                value={String(data.valid_days)}
                options={validDays.map((days) => ({
                    value: String(days),
                    label: days === 1 ? t('invite.term_one_day') : t('invite.term_days', { days }),
                    icon: 'clock',
                }))}
                onChange={(days) => form.setData('valid_days', Number(days))}
                error={errors.valid_days}
            />
            <Select
                label={t('invite.target')}
                icon="forward"
                value={data.target}
                options={[
                    { value: '', label: t('invite.target_profile'), icon: 'user' },
                    ...targets.map((target) => ({
                        value: target.id,
                        label: t('invite.target_post', { text: target.text }),
                        icon: 'posts' as const,
                    })),
                ]}
                onChange={(target) => form.setData('target', target)}
                error={errors.target}
            />
            <LiveCheck busy={form.validating} />
            <ErrorText>{(errors as Record<string, string>).invitation}</ErrorText>
            <Button icon="create" busy={form.processing}>
                {t('invite.create')}
            </Button>
        </FormCard>
    );
}

Invitations.layout = inApp((_: Props, t) => ({ title: t('invite.title') }));
