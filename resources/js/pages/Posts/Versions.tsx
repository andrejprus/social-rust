import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { ConfirmDialog } from '../../components/Dialog';
import { FormCard } from '../../components/Form';
import { Pager } from '../../components/Pager';
import type { PostStage } from '../../components/posts/types';
import { Button, buttonClass, ErrorText, Field } from '../../components/ui';
import { When } from '../../components/When';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { inApp } from '../../layouts/frames';

export interface Sibling {
    id: string;
    excerpt: string;
    purpose: string | null;
    stage: PostStage;
    version: number;
    updatedAt: string;
}

interface Point {
    id: number;
    name: string | null;
    excerpt: string;
    pictures: number;
    at: string;
}

export default function Versions({
    draft,
    points,
    branches,
    maxName,
    maxPurpose,
}: {
    draft: Sibling;
    points: { items: Point[]; total: number; previous: string | null; next: string | null };
    branches: Sibling[];
    maxName: number;
    maxPurpose: number;
}) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'name' | 'branch' | 'restore'>();
    const [name, setName] = useState('');
    const [purpose, setPurpose] = useState('');
    const [restoring, setRestoring] = useState<Point | null>(null);

    return (
        <>
            <h1 className="title-page">{t('posts.versions')}</h1>
            <p className="muted break-words">{draft.excerpt || t('posts.no_words')}</p>
            <Link href={`/posts/${draft.id}/edit`} className={buttonClass('secondary')}>
                <AppIcon name="back" />
                {t('posts.back_to_draft')}
            </Link>
            <ErrorText>{errors.version}</ErrorText>

            <FormCard
                title={t('posts.name_point')}
                icon="save"
                onSubmit={() =>
                    router.post(
                        `/posts/${draft.id}/checkpoints`,
                        { name },
                        action.track('name', { preserveScroll: true, onSuccess: () => setName('') }),
                    )
                }
            >
                <Field
                    label={t('posts.point_name')}
                    icon="edit"
                    maxLength={maxName}
                    value={name}
                    error={errors.name}
                    onChange={(event) => setName(event.target.value)}
                />
                <Button icon="save" busy={action.running === 'name'}>
                    {t('posts.save_point')}
                </Button>
            </FormCard>

            <section className="card-body form-stack" aria-labelledby="points">
                <h2 id="points" className="title-card label-icon">
                    <AppIcon name="history" />
                    {t('posts.points')}
                </h2>
                {points.items.length === 0 ? (
                    <p className="muted">{t('posts.no_points')}</p>
                ) : (
                    <ul className="rows">
                        {points.items.map((point) => (
                            <li key={point.id} className="form-stack py-3">
                                <h3 className="font-semibold break-words">{point.name ?? t('posts.checkpoint')}</h3>
                                <p className="break-words">{point.excerpt || t('posts.no_words')}</p>
                                <p className="muted">
                                    <When text="posts.saved_on" at={point.at} time />
                                </p>
                                {point.pictures > 0 && (
                                    <p className="muted">{t('posts.point_pictures', { count: point.pictures })}</p>
                                )}
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="undo"
                                    onClick={() => setRestoring(point)}
                                >
                                    {t('posts.restore_point')}
                                </Button>
                            </li>
                        ))}
                    </ul>
                )}
                <Pager label={t('posts.points')} previous={points.previous} next={points.next} />
            </section>

            <FormCard
                title={t('posts.new_branch')}
                icon="compare"
                onSubmit={() => router.post(`/posts/${draft.id}/branches`, { purpose }, action.track('branch', {}))}
            >
                <Field
                    label={t('posts.branch_purpose')}
                    icon="about"
                    maxLength={maxPurpose}
                    value={purpose}
                    error={errors.purpose}
                    onChange={(event) => setPurpose(event.target.value)}
                />
                <Button icon="create" busy={action.running === 'branch'}>
                    {t('posts.make_branch')}
                </Button>
            </FormCard>

            {branches.length > 0 && (
                <section className="card-body form-stack" aria-labelledby="branches">
                    <h2 id="branches" className="title-card label-icon">
                        <AppIcon name="compare" />
                        {t('posts.branches')}
                    </h2>
                    <ul className="rows">
                        {branches.map((branch) => (
                            <li key={branch.id} className="form-stack py-3">
                                <h3 className="font-semibold break-words">{branch.purpose ?? t('posts.original')}</h3>
                                <p className="break-words">{branch.excerpt || t('posts.no_words')}</p>
                                <div className="flex flex-wrap gap-2">
                                    <Link
                                        href={`/posts/${draft.id}/compare?with=${branch.id}`}
                                        className={buttonClass('secondary')}
                                    >
                                        <AppIcon name="compare" />
                                        {t('posts.compare')}
                                    </Link>
                                    <Link href={`/posts/${branch.id}/edit`} className={buttonClass('secondary')}>
                                        <AppIcon name="edit" />
                                        {t('posts.open')}
                                    </Link>
                                </div>
                            </li>
                        ))}
                    </ul>
                </section>
            )}

            <ConfirmDialog
                open={restoring !== null}
                title={t('posts.restore_point_title')}
                text={t('posts.restore_point_text')}
                confirmLabel={t('posts.restore_point')}
                icon="undo"
                variant="primary"
                busy={action.running === 'restore'}
                onConfirm={() =>
                    router.post(
                        `/posts/${draft.id}/checkpoints/${restoring!.id}/restore`,
                        { version: draft.version },
                        action.track('restore', { onSuccess: () => setRestoring(null) }),
                    )
                }
                onClose={() => setRestoring(null)}
            />
        </>
    );
}

Versions.layout = inApp((_, t) => ({ title: t('posts.versions') }));
