import { Link, router, usePage } from '@inertiajs/react';
import { useId, useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Form, FormCard } from '../../components/Form';
import { Skeleton } from '../../components/Loading';
import { PersonRow } from '../../components/PersonRow';
import { Select } from '../../components/Select';
import { Button, ErrorText, Field } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import type { CircleSummary, PersonSummary } from '../../types';
import { inFriends } from '../../layouts/frames';

interface Compared {
    onlyFirst: PersonSummary[];
    onlySecond: PersonSummary[];
    both: PersonSummary[];
}

export default function CircleCompare({
    circles,
    first,
    second,
    compared,
}: {
    circles: CircleSummary[];
    first: number | null;
    second: number | null;
    compared: Compared | null;
}) {
    const t = useT();
    const action = useAction();
    const comparing = useLatched(action.running === 'compare');
    const [one, setOne] = useState(first ? String(first) : '');
    const [other, setOther] = useState(second ? String(second) : '');
    const options = [
        { value: '', label: t('circles.choose_circle'), icon: 'circles' as const },
        ...circles.map((circle) => ({ value: String(circle.id), label: circle.name, icon: 'circles' as const })),
    ];
    const name = (id: number | null) => circles.find((circle) => circle.id === id)?.name ?? '';

    return (
        <>
            <p>
                <Link href="/circles" className="link">
                    <AppIcon name="back" />
                    {t('circles.back')}
                </Link>
            </p>
            <FormCard
                title={t('circles.compare_title')}
                method="get"
                action="/circles/compare"
                onSubmit={() =>
                    router.get(
                        '/circles/compare',
                        one && other ? { first: one, second: other } : {},
                        action.track('compare', {
                            only: ['first', 'second', 'compared'],
                            preserveScroll: true,
                            preserveState: true,
                        }),
                    )
                }
            >
                <Select
                    label={t('circles.first')}
                    name="first"
                    icon="circles"
                    value={one}
                    options={options}
                    onChange={setOne}
                />
                <Select
                    label={t('circles.second')}
                    name="second"
                    icon="circles"
                    value={other}
                    options={options}
                    onChange={setOther}
                />
                <Button icon="compare" busy={action.running === 'compare'}>
                    {t('circles.compare_submit')}
                </Button>
            </FormCard>
            {comparing && <Skeleton shape="list" />}
            {!comparing && compared && (
                <>
                    <Group title={t('circles.both')} people={compared.both} />
                    <Group title={t('circles.only_in', { name: name(first) })} people={compared.onlyFirst} />
                    <Group title={t('circles.only_in', { name: name(second) })} people={compared.onlySecond} />
                </>
            )}
            {circles.length > 0 && <Combine options={options} />}
        </>
    );
}

function Group({ title, people }: { title: string; people: PersonSummary[] }) {
    const t = useT();
    const id = useId();

    return (
        <section className="card-body form-stack" aria-labelledby={id}>
            <h2 id={id} className="title-card">
                {title} ({people.length})
            </h2>
            {people.length === 0 ? (
                <p className="muted">{t('circles.nobody')}</p>
            ) : (
                <ul className="rows">
                    {people.map((person) => (
                        <PersonRow key={person.id} person={person} />
                    ))}
                </ul>
            )}
        </section>
    );
}

function Combine({ options }: { options: { value: string; label: string; icon: 'circles' }[] }) {
    const t = useT();
    const action = useAction();
    const errors = usePage().props.errors;
    const [values, setValues] = useState({ how: 'union', first: '', second: '', name: '' });

    return (
        <section className="card-body form-stack">
            <Form
                title={t('circles.combine_title')}
                intro={<p className="muted">{t('circles.combine_text')}</p>}
                onSubmit={() =>
                    router.post(
                        '/circles/combinations',
                        {
                            how: values.how,
                            first: values.first ? Number(values.first) : null,
                            second: values.how !== 'copy' && values.second ? Number(values.second) : null,
                            name: values.name,
                        },
                        action.track('combine', { preserveScroll: true, preserveState: 'errors' }),
                    )
                }
            >
                <Select
                    label={t('circles.how')}
                    name="how"
                    icon="merge"
                    value={values.how}
                    options={[
                        { value: 'copy', label: t('circles.how_copy'), icon: 'copy' },
                        { value: 'union', label: t('circles.how_union'), icon: 'merge' },
                        { value: 'difference', label: t('circles.how_difference'), icon: 'compare' },
                    ]}
                    onChange={(how) => setValues({ ...values, how })}
                    error={errors.how}
                />
                <Select
                    label={t('circles.first')}
                    name="first"
                    icon="circles"
                    value={values.first}
                    options={options}
                    onChange={(first) => setValues({ ...values, first })}
                    error={errors.first}
                />
                {values.how !== 'copy' && (
                    <Select
                        label={t('circles.second')}
                        name="second"
                        icon="circles"
                        value={values.second}
                        options={options}
                        onChange={(second) => setValues({ ...values, second })}
                        error={errors.second}
                    />
                )}
                <Field
                    label={t('circles.new_name')}
                    name="name"
                    icon="edit"
                    autoComplete="off"
                    maxLength={50}
                    value={values.name}
                    onChange={(event) => setValues({ ...values, name: event.target.value })}
                    error={errors.name}
                />
                <ErrorText>{errors.confirmed}</ErrorText>
                <Button icon="merge" busy={action.running === 'combine'}>
                    {t('circles.create')}
                </Button>
            </Form>
        </section>
    );
}

CircleCompare.layout = inFriends((_, t) => t('circles.compare'));
