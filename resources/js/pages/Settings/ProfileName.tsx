import { router, useForm, usePage } from '@inertiajs/react';

import { CopyLink } from '../../components/CopyLink';
import { HandleField } from '../../components/HandleField';
import { Button, Field } from '../../components/ui';
import SettingsLayout from '../../layouts/SettingsLayout';
import { useT } from '../../lib/i18n';

type NameOrder = 'given_first' | 'family_first';

interface Props {
    name: {
        firstName: string;
        lastName: string;
        latinName: string | null;
        pronunciation: string | null;
        order: NameOrder;
    };
    latinSuggestion: string | null;
    handle: string;
    url: string;
    addressBase: string;
    qrCode: string;
    nextChangeAt: string | null;
    periods: { cooldown: number; reservation: number; redirect: number };
    suggestions: string[];
    history: { id: number; handle: string; reservedUntil: string | null; redirectUntil: string | null }[];
    disputes: { handle: string; brand: string }[];
}

export default function ProfileName(props: Props) {
    const t = useT();
    const { locale } = usePage().props;
    const date = (value: string) =>
        new Intl.DateTimeFormat(locale.replace('_', '-'), { dateStyle: 'long', timeZone: 'UTC' }).format(
            new Date(value),
        );
    const name = useForm({
        first_name: props.name.firstName,
        last_name: props.name.lastName,
        latin_name: props.name.latinName ?? '',
        pronunciation: props.name.pronunciation ?? '',
        name_order: props.name.order,
    });
    const handle = useForm({ handle: props.handle, redirect: false });
    const dispute = useForm({ handle: '', brand: '', details: '' });
    const { first_name: first, last_name: last } = name.data;
    const orders: Record<NameOrder, string> = {
        given_first: `${first} ${last}`.trim(),
        family_first: `${last} ${first}`.trim(),
    };

    return (
        <SettingsLayout title={t('settings.name')}>
            <section className="card-body">
                <h2 className="title-card">{t('name.title')}</h2>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        name.put('/settings/name', { preserveScroll: true });
                    }}
                    className="form-stack"
                >
                    <div className="form-pair">
                        <Field
                            label={t('field.first_name')}
                            name="first_name"
                            autoComplete="given-name"
                            maxLength={100}
                            value={first}
                            onChange={(event) => name.setData('first_name', event.target.value)}
                            error={name.errors.first_name}
                        />
                        <Field
                            label={t('field.last_name_optional')}
                            name="last_name"
                            autoComplete="family-name"
                            maxLength={100}
                            value={last}
                            onChange={(event) => name.setData('last_name', event.target.value)}
                            error={name.errors.last_name}
                        />
                    </div>
                    <fieldset>
                        <legend className="label">{t('name.order')}</legend>
                        <div className="flex flex-wrap gap-2">
                            {(['given_first', 'family_first'] as const).map((order) => (
                                <Button
                                    key={order}
                                    type="button"
                                    variant={name.data.name_order === order ? 'primary' : 'secondary'}
                                    aria-pressed={name.data.name_order === order}
                                    onClick={() => name.setData('name_order', order)}
                                >
                                    {t(`name.${order}`)}: {orders[order]}
                                </Button>
                            ))}
                        </div>
                    </fieldset>
                    <Field
                        label={t('field.latin_name')}
                        name="latin_name"
                        maxLength={200}
                        value={name.data.latin_name}
                        onChange={(event) => name.setData('latin_name', event.target.value)}
                        error={name.errors.latin_name}
                    />
                    {props.latinSuggestion && props.latinSuggestion !== name.data.latin_name && (
                        <Button
                            type="button"
                            variant="secondary"
                            onClick={() => name.setData('latin_name', props.latinSuggestion!)}
                        >
                            {t('name.use_latin', { name: props.latinSuggestion })}
                        </Button>
                    )}
                    <Field
                        label={t('field.pronunciation')}
                        name="pronunciation"
                        maxLength={200}
                        value={name.data.pronunciation}
                        onChange={(event) => name.setData('pronunciation', event.target.value)}
                        error={name.errors.pronunciation}
                    />
                    <Button disabled={name.processing}>{t('common.save')}</Button>
                </form>
            </section>

            <section className="card-body form-stack">
                <h2 className="title-card">{t('handle.title')}</h2>
                <p className="break-all">
                    <a href={props.url} className="link">
                        {props.url}
                    </a>
                </p>
                <CopyLink path={`/u/${props.handle}`} />
                <ul className="muted">
                    <li>{t('handle.consequence_links', { base: props.addressBase })}</li>
                    <li>{t('handle.consequence_reserved', { days: props.periods.reservation })}</li>
                    <li>{t('handle.consequence_cooldown', { days: props.periods.cooldown })}</li>
                </ul>
                {props.nextChangeAt && <p>{t('handle.cooldown', { date: date(props.nextChangeAt) })}</p>}
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        handle.put('/settings/handle', { preserveScroll: true });
                    }}
                    className="form-stack"
                >
                    <HandleField
                        value={handle.data.handle}
                        onChange={(value) => handle.setData('handle', value)}
                        error={handle.errors.handle}
                    />
                    {props.suggestions.length > 0 && (
                        <div className="flex flex-wrap gap-2" role="group" aria-label={t('handle.suggestions')}>
                            {props.suggestions.map((suggestion) => (
                                <Button
                                    key={suggestion}
                                    type="button"
                                    variant="secondary"
                                    onClick={() => handle.setData('handle', suggestion)}
                                >
                                    @{suggestion}
                                </Button>
                            ))}
                        </div>
                    )}
                    <Button
                        type="button"
                        variant={handle.data.redirect ? 'primary' : 'secondary'}
                        aria-pressed={handle.data.redirect}
                        onClick={() => handle.setData('redirect', !handle.data.redirect)}
                    >
                        {t('handle.redirect', { days: props.periods.redirect })}
                    </Button>
                    <Button disabled={handle.processing}>{t('handle.save')}</Button>
                </form>
            </section>

            <section className="card-body form-stack">
                <h2 className="title-card">{t('handle.qr_title')}</h2>
                <img
                    src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(props.qrCode)}`}
                    alt={t('handle.qr_alt')}
                    className="qr"
                />
                <p className="muted">{t('handle.qr_hint')}</p>
            </section>

            {props.history.length > 0 && (
                <section className="card-body form-stack">
                    <h2 className="title-card">{t('handle.history')}</h2>
                    <p className="muted">{t('handle.history_private')}</p>
                    <ul className="form-stack">
                        {props.history.map((entry) => (
                            <li key={entry.id} className="break-all">
                                <strong>@{entry.handle}</strong>{' '}
                                {entry.reservedUntil && t('handle.reserved_until', { date: date(entry.reservedUntil) })}
                                {entry.redirectUntil && (
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span>{t('handle.redirects_until', { date: date(entry.redirectUntil) })}</span>
                                        <Button
                                            type="button"
                                            variant="secondary"
                                            onClick={() =>
                                                router.delete(`/settings/handle-redirects/${entry.id}`, {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            {t('handle.cancel_redirect')}
                                        </Button>
                                    </div>
                                )}
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            <section className="card-body form-stack">
                <h2 className="title-card">{t('dispute.title')}</h2>
                <p className="muted">{t('dispute.hint')}</p>
                <form
                    noValidate
                    onSubmit={(event) => {
                        event.preventDefault();
                        dispute.post('/settings/handle-disputes', {
                            preserveScroll: true,
                            onSuccess: () => dispute.reset(),
                        });
                    }}
                    className="form-stack"
                >
                    <Field
                        label={t('dispute.handle')}
                        name="dispute_handle"
                        autoCapitalize="none"
                        maxLength={30}
                        value={dispute.data.handle}
                        onChange={(event) => dispute.setData('handle', event.target.value)}
                        error={dispute.errors.handle}
                    />
                    <Field
                        label={t('dispute.brand')}
                        name="brand"
                        maxLength={100}
                        value={dispute.data.brand}
                        onChange={(event) => dispute.setData('brand', event.target.value)}
                        error={dispute.errors.brand}
                    />
                    <Field
                        label={t('dispute.details')}
                        name="details"
                        maxLength={1000}
                        value={dispute.data.details}
                        onChange={(event) => dispute.setData('details', event.target.value)}
                        error={dispute.errors.details}
                    />
                    <Button disabled={dispute.processing} variant="secondary">
                        {t('dispute.send')}
                    </Button>
                </form>
                {props.disputes.map((item) => (
                    <p key={item.handle} className="break-all">
                        {t('dispute.open', { handle: item.handle, brand: item.brand })}
                    </p>
                ))}
            </section>
        </SettingsLayout>
    );
}
