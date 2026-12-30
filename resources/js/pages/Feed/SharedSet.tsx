import { Link, useForm } from '@inertiajs/react';

import { AppIcon } from '../../components/AppIcon';
import { Switch } from '../../components/Choice';
import { fieldIcons, SetCover, valueName, type Cover, type CoverPicture } from '../../components/feed/sets';
import { FormCard } from '../../components/Form';
import { Avatar, Button, buttonClass, ErrorText } from '../../components/ui';
import { useT, type Key } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

interface Props {
    set: {
        name: string;
        description: string;
        cover: Cover;
        picture?: CoverPicture | null;
        windowDays: 0 | 1 | 7 | 30 | 90;
        matchAll: boolean;
    };
    owner: PersonSummary | null;
    own: boolean;
    authors: PersonSummary[];
    topics: string[];
    criteria: { group: number; field: string; value: string }[];
    token: string;
}

export default function FeedSharedSet({ set, owner, own, authors, topics, criteria, token }: Props) {
    const t = useT();
    const form = useForm({ follow_updates: true });
    const errors = form.errors as Partial<Record<string, string>>;

    return (
        <>
            <h1 className="title-page label-icon break-words">
                <SetCover cover={set.cover} picture={set.picture} />
                {set.name}
            </h1>
            {owner && <p className="muted">{t('feedsets.shared_by', { name: owner.name })}</p>}
            {set.description && <p className="break-words">{set.description}</p>}
            <section className="card-body form-stack" aria-labelledby="shared">
                <h2 id="shared" className="title-card label-icon">
                    <AppIcon name="rss" />
                    {t('feedsets.sources')}
                </h2>
                <p className="muted label-icon">
                    <AppIcon name="calendar" />
                    {t(`feedsets.window_${set.windowDays}`)}
                </p>
                {authors.length === 0 && topics.length === 0 && <p className="muted">{t('feedsets.shared_nothing')}</p>}
                {authors.length > 0 && (
                    <>
                        <h3 className="font-semibold">{t('feedsets.shared_authors')}</h3>
                        <ul className="form-stack">
                            {authors.map((person) => (
                                <li key={person.id} className="row">
                                    <Avatar user={person} />
                                    <Link href={`/u/${person.handle}`} className="link min-w-0 break-words">
                                        {person.name}
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    </>
                )}
                {topics.length > 0 && (
                    <>
                        <h3 className="font-semibold">{t('feedsets.shared_topics')}</h3>
                        <ul className="chips">
                            {topics.map((topic) => (
                                <li key={topic} className="status status-quiet">
                                    <AppIcon name="list" />
                                    {t(`interest.${topic}` as Key)}
                                </li>
                            ))}
                        </ul>
                    </>
                )}
                {criteria.length > 0 && (
                    <>
                        <h3 className="font-semibold">{t('feedsets.criteria')}</h3>
                        <p className="muted">{t('feedsets.criteria_hint')}</p>
                        <ul className="form-stack">
                            {criteria.map((row) => (
                                <li key={`${row.group}-${row.field}-${row.value}`} className="label-icon break-words">
                                    <AppIcon name={fieldIcons[row.field] ?? 'filter'} />
                                    {t('feedsets.group_number', { number: row.group })}
                                    {' · '}
                                    {t('feedsets.condition', {
                                        field: t(`feedsets.field_${row.field}` as Key),
                                        value: valueName({ kind: row.field, value: row.value, name: null }, t),
                                    })}
                                </li>
                            ))}
                        </ul>
                    </>
                )}
            </section>
            {own && <p className="muted">{t('feedsets.shared_own')}</p>}
            <FormCard
                title={t('feedsets.copy_title')}
                onSubmit={() => form.post(`/feed/shared/${token}`, { preserveScroll: true })}
            >
                <Switch
                    label={t('feedsets.follow_updates')}
                    checked={form.data.follow_updates}
                    onChange={(event) => form.setData('follow_updates', event.target.checked)}
                />
                <ErrorText>{errors.limit}</ErrorText>
                <Button icon="copy" busy={form.processing}>
                    {t('feedsets.copy')}
                </Button>
            </FormCard>
            <Link href="/feed/sets" className={buttonClass('secondary')}>
                <AppIcon name="list" />
                {t('feedsets.title')}
            </Link>
        </>
    );
}

FeedSharedSet.layout = inApp<Props>(({ set }) => ({ title: set.name }));
