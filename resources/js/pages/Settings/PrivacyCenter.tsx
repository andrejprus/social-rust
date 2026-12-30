import { Link, router, useForm } from '@inertiajs/react';
import { useId, useState, type ReactNode } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { PrivacyScale } from '../../components/PrivacyScale';
import { audienceIcons, audiences } from '../../components/AudienceSelect';
import { Switch } from '../../components/Choice';
import { DeferredBlock } from '../../components/DeferredBlock';
import { ConfirmDialog } from '../../components/Dialog';
import { FilterPanel, type FilterField, type FilterValues } from '../../components/FilterPanel';
import { FormCard } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { Pager } from '../../components/Pager';
import { PersonCheck } from '../../components/PersonCheck';
import { NewPosts, OlderPosts, type BulkChange, type PostDefaults } from '../../components/posts/PostPrivacy';
import { profilePartNames as partNames, profileParts as parts } from '../../components/profileParts';
import { ReachText } from '../../components/Reach';
import { Select } from '../../components/Select';
import { Avatar, Button, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { Audience, ProfilePart, Reach } from '../../types';
import { inSettings } from '../../layouts/frames';

/** What excluding somebody, or taking it back, can alter. */
const CHANGED = ['rules', 'exceptions', 'limitedMode', 'status', 'navigation'];

export interface Rule {
    part: ProfilePart;
    audience: Audience;
    excluded: number;
    reach: Reach;
    matches: boolean;
}

export interface Exception {
    id: number;
    part: ProfilePart;
    person: { name: string; handle: string; avatarUrl: string | null } | null;
}

export interface Exceptions {
    items: Exception[];
    total: number;
    previous: string | null;
    next: string | null;
}

/** The same test the server applies, for the count shown before the filters are applied. */
export function matches(rule: Rule, filters: FilterValues) {
    const is = (wanted: string | undefined, value: string) => !wanted || wanted === value;
    const exclusions: Record<string, boolean> = { '': true, with: rule.excluded > 0, without: rule.excluded === 0 };

    return is(filters.object, rule.part) && is(filters.access, rule.audience) && !!exclusions[filters.exclusions ?? ''];
}

export default function PrivacyCenter({
    limitedMode,
    rules,
    exceptions,
    filters,
    postDefaults,
    bulk,
    mentions,
}: {
    limitedMode: boolean;
    rules: Rule[];
    /** Arrives after the page. */
    exceptions?: Exceptions;
    filters: { object: string; access: string; exclusions: string };
    postDefaults: PostDefaults;
    bulk: BulkChange | null;
    mentions: MentionPolicy;
}) {
    const t = useT();
    const action = useAction<string>();
    const refreshing = useLatched(action.running === 'list');
    const shown = rules.filter((rule) => rule.matches);

    const fields: FilterField[] = [
        {
            name: 'object',
            label: t('privacy.filter_object'),
            icon: 'user',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                ...partNames.map((part) => ({ value: part, label: t(parts[part].label), icon: parts[part].icon })),
            ],
        },
        {
            name: 'access',
            label: t('privacy.filter_access'),
            icon: 'everyone',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                ...audiences.map((audience) => ({
                    value: audience,
                    label: t(`audience.${audience}`),
                    icon: audienceIcons[audience],
                })),
            ],
        },
        {
            name: 'exclusions',
            label: t('privacy.filter_exclusions'),
            icon: 'forbidden',
            options: [
                { value: '', label: t('privacy.filter_any'), icon: 'list-check' },
                { value: 'with', label: t('privacy.filter_with'), icon: 'forbidden' },
                { value: 'without', label: t('privacy.filter_without'), icon: 'done' },
            ],
        },
    ];
    const apply = (values: FilterValues) =>
        router.get(
            '/settings/privacy',
            Object.fromEntries(Object.entries(values).filter(([, value]) => value)),
            action.track('list', {
                only: ['rules', 'exceptions', 'filters', 'status'],
                preserveScroll: true,
                preserveState: true,
            }),
        );

    return (
        <>
            <Card title={t('privacy.rules_title')} icon="lock">
                <p className="muted">{t('privacy.rules_text')}</p>
                <PrivacyScale />
                <FilterPanel
                    fields={fields}
                    value={filters}
                    total={rules.length}
                    count={(values) => rules.filter((rule) => matches(rule, values)).length}
                    busy={action.running === 'list'}
                    onApply={apply}
                />
                {refreshing ? (
                    <Skeleton shape="list" />
                ) : shown.length === 0 ? (
                    <p className="muted">{t('filter.none')}</p>
                ) : (
                    <ul className="rows">
                        {shown.map((rule) => (
                            <li key={rule.part} className="row">
                                <AppIcon name={parts[rule.part].icon} />
                                <div className="min-w-0 flex-1">
                                    <h3 className="font-semibold">{t(parts[rule.part].label)}</h3>
                                    <p className="label-icon">
                                        <AppIcon name={audienceIcons[rule.audience]} />
                                        {t(`audience.${rule.audience}`)}
                                    </p>
                                    <ReachText reach={rule.reach} />
                                    {rule.excluded > 0 && (
                                        <p className="muted">
                                            {rule.excluded === 1
                                                ? t('privacy.excluded_one')
                                                : t('privacy.excluded_many', { count: rule.excluded })}
                                        </p>
                                    )}
                                </div>
                            </li>
                        ))}
                    </ul>
                )}
                <Link href="/settings/profile" className="link">
                    <AppIcon name="edit" />
                    {t('privacy.change')}
                </Link>
            </Card>

            <Mentions policy={mentions} />
            <NewPosts defaults={postDefaults} />
            <OlderPosts last={bulk} />
            <Exclude />
            <Excluded exceptions={exceptions} refreshing={refreshing} action={action} />
            <PersonCheck />
            <LimitedMode on={limitedMode} />

            <Card title={t('privacy.finding_title')}>
                <p className="label-icon">
                    <AppIcon name="lock" />
                    {t('privacy.phone_note')}
                </p>
            </Card>
        </>
    );
}

function Card({ title, icon, children }: { title: string; icon?: IconName; children: ReactNode }) {
    const id = useId();

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className={`title-card ${icon ? 'label-icon' : ''}`}>
                {icon && <AppIcon name={icon} />}
                {title}
            </h2>
            {children}
        </section>
    );
}

interface MentionPolicy {
    audience: 'members' | 'friends' | 'only_me';
    review: boolean;
}

const mentionAudiences: { value: MentionPolicy['audience']; icon: IconName }[] = [
    { value: 'members', icon: 'groups' },
    { value: 'friends', icon: 'friends' },
    { value: 'only_me', icon: 'forbidden' },
];

/** Who may mention the person, and whether a public post waits for their yes. */
function Mentions({ policy }: { policy: MentionPolicy }) {
    const t = useT();
    const form = useForm({ audience: policy.audience, review: policy.review });

    return (
        <FormCard
            title={t('privacy.mentions_title')}
            icon="at"
            intro={<p className="muted">{t('privacy.mentions_text')}</p>}
            onSubmit={() => form.put('/settings/privacy/mentions', { preserveScroll: true })}
        >
            <Select
                label={t('privacy.mentions_who')}
                icon="at"
                value={form.data.audience}
                options={mentionAudiences.map(({ value, icon }) => ({
                    value,
                    label: t(`privacy.mentions_${value}`),
                    icon,
                }))}
                onChange={(value) => form.setData('audience', value as MentionPolicy['audience'])}
                error={form.errors.audience}
            />
            <Switch
                label={t('privacy.mentions_review')}
                icon="check"
                name="review"
                checked={form.data.review}
                onChange={(event) => form.setData('review', event.target.checked)}
            />
            <Button icon="save" busy={form.processing}>
                {t('privacy.mentions_save')}
            </Button>
        </FormCard>
    );
}

function Exclude() {
    const t = useT();
    const form = useForm({ handle: '', part: 'bio' as ProfilePart });

    return (
        <FormCard
            title={t('privacy.exclude_title')}
            intro={<p className="muted">{t('privacy.exclude_intro')}</p>}
            onSubmit={() => {
                form.post('/settings/privacy/exceptions', {
                    only: CHANGED,
                    preserveScroll: true,
                    preserveState: true,
                    onSuccess: () => form.reset('handle'),
                });
            }}
        >
            <Field
                label={t('privacy.exclude_handle')}
                name="handle"
                icon="at"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                maxLength={100}
                value={form.data.handle}
                onChange={(event) => form.setData('handle', event.target.value)}
                error={form.errors.handle}
            />
            <Select
                label={t('privacy.exclude_part')}
                name="part"
                icon={parts[form.data.part].icon}
                value={form.data.part}
                options={partNames.map((part) => ({
                    value: part,
                    label: t(parts[part].label),
                    icon: parts[part].icon,
                }))}
                onChange={(part) => form.setData('part', part as ProfilePart)}
                error={form.errors.part}
            />
            <Button icon="forbidden" busy={form.processing}>
                {t('privacy.exclude_submit')}
            </Button>
        </FormCard>
    );
}

function Excluded({
    exceptions,
    refreshing,
    action,
}: {
    exceptions?: Exceptions;
    refreshing: boolean;
    action: ReturnType<typeof useAction<string>>;
}) {
    const t = useT();
    const [asking, setAsking] = useState<{ id: number; text: string } | null>(null);
    const remove = (id: number, confirmed: boolean) =>
        router.delete(
            `/settings/privacy/exceptions/${id}`,
            action.track(`remove-${id}`, {
                data: { confirm_widening: confirmed },
                only: CHANGED,
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setAsking(null),
                onError: (errors) => setAsking({ id, text: errors.confirm_widening }),
            }),
        );

    return (
        <Card title={t('privacy.excluded_title')}>
            <DeferredBlock name="exceptions">
                {() => {
                    if (!exceptions) return <Skeleton shape="list" />;
                    const { items, previous, next } = exceptions;

                    return (
                        <>
                            {refreshing ? (
                                <Skeleton shape="list" />
                            ) : items.length === 0 ? (
                                <p className="muted">{t('privacy.excluded_empty')}</p>
                            ) : (
                                <ul className="rows">
                                    {items.map((entry) => {
                                        const name = entry.person?.name ?? t('privacy.excluded_hidden');

                                        return (
                                            <li key={entry.id} className="row flex-wrap">
                                                {entry.person ? (
                                                    <Avatar user={entry.person} className="avatar-small" />
                                                ) : (
                                                    <AppIcon name="user" />
                                                )}
                                                <div className="min-w-0 flex-1 basis-40">
                                                    <p className="font-semibold break-words">{name}</p>
                                                    {entry.person && (
                                                        <Link
                                                            href={`/u/${entry.person.handle}`}
                                                            className="link break-all"
                                                        >
                                                            <AppIcon name="at" />
                                                            {entry.person.handle}
                                                        </Link>
                                                    )}
                                                    <p className="muted label-icon">
                                                        <AppIcon name={parts[entry.part].icon} />
                                                        {t(parts[entry.part].label)}
                                                    </p>
                                                </div>
                                                <Button
                                                    type="button"
                                                    variant="secondary"
                                                    icon="delete"
                                                    busy={action.running === `remove-${entry.id}`}
                                                    aria-label={t('privacy.remove_label', {
                                                        name,
                                                        part: t(parts[entry.part].label),
                                                    })}
                                                    onClick={() => remove(entry.id, false)}
                                                >
                                                    {t('privacy.remove')}
                                                </Button>
                                            </li>
                                        );
                                    })}
                                </ul>
                            )}
                            <Pager
                                label={t('privacy.excluded_title')}
                                previous={previous}
                                next={next}
                                visit={action.track('list', { only: ['exceptions', 'status'] })}
                            />
                        </>
                    );
                }}
            </DeferredBlock>
            <ConfirmDialog
                open={asking !== null}
                title={t('privacy.widening_title')}
                text={asking?.text ?? ''}
                confirmLabel={t('privacy.widening_confirm')}
                icon="everyone"
                variant="primary"
                busy={action.running !== null}
                onClose={() => setAsking(null)}
                onConfirm={() => asking && remove(asking.id, true)}
            />
        </Card>
    );
}

function LimitedMode({ on }: { on: boolean }) {
    const t = useT();
    const form = useForm({ limited_mode: on, confirm_widening: false });
    const save = (confirmed: boolean) => {
        form.transform((data) => ({ ...data, confirm_widening: confirmed }));
        form.put('/settings/privacy', { preserveScroll: true });
    };

    return (
        <FormCard
            title={t('privacy.limited_title')}
            intro={<p className="muted">{t('privacy.limited_text')}</p>}
            onSubmit={() => save(false)}
            after={
                <ConfirmDialog
                    open={Boolean(form.errors.confirm_widening)}
                    title={t('privacy.widening_title')}
                    text={form.errors.confirm_widening ?? ''}
                    confirmLabel={t('privacy.widening_confirm')}
                    icon="everyone"
                    variant="primary"
                    busy={form.processing}
                    onClose={() => form.clearErrors('confirm_widening')}
                    onConfirm={() => save(true)}
                />
            }
        >
            <Switch
                label={t('privacy.limited_label')}
                icon="shield"
                name="limited_mode"
                checked={form.data.limited_mode}
                onChange={(event) => form.setData('limited_mode', event.target.checked)}
            />
            <Button icon="save" busy={form.processing}>
                {t('common.save')}
            </Button>
        </FormCard>
    );
}

PrivacyCenter.layout = inSettings((_, t) => t('settings.privacy'));
