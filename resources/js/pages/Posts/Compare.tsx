import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon, type IconName } from '../../components/AppIcon';
import { Checkbox } from '../../components/Choice';
import { Form } from '../../components/Form';
import { PostBody } from '../../components/posts/PostBody';
import type { PostBlock } from '../../components/posts/types';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import type { Sibling } from './Versions';
import { inApp } from '../../layouts/frames';

type Difference = 'same' | 'changed' | 'only_here' | 'only_there';

interface Comparison {
    here: Sibling;
    there: Sibling;
    editable: boolean;
    rows: { key: string; difference: Difference; here: PostBlock | null; there: PostBlock | null }[];
}

const icons: Record<Difference, IconName> = {
    same: 'check',
    changed: 'edit',
    only_here: 'back',
    only_there: 'forward',
};

function Side({ title, block }: { title: string; block: PostBlock | null }) {
    const t = useT();

    return (
        <div className="version-side">
            <h3 className="font-semibold break-words">{title}</h3>
            {block === null ? (
                <p className="muted">{t('posts.not_in_this')}</p>
            ) : (
                <PostBody blocks={[block]} level={3} />
            )}
        </div>
    );
}

export default function Compare({ comparison }: { comparison: Comparison }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'merge'>();
    const [chosen, setChosen] = useState<string[]>([]);
    const { here, there, rows, editable } = comparison;
    const differences = rows.filter((row) => row.difference !== 'same');

    return (
        <>
            <Link href={`/posts/${here.id}/versions`} className={buttonClass('secondary')}>
                <AppIcon name="back" />
                {t('posts.versions')}
            </Link>
            <section className="card-body form-stack">
                <Form
                    title={t('posts.compare_title')}
                    icon="compare"
                    level={1}
                    intro={
                        <p className="muted">
                            {differences.length === 0
                                ? t('posts.no_differences')
                                : t('posts.differences', { count: differences.length })}
                        </p>
                    }
                    onSubmit={() =>
                        router.post(
                            `/posts/${here.id}/merge`,
                            { with: there.id, keys: chosen, version: here.version, with_version: there.version },
                            action.track('merge', {}),
                        )
                    }
                >
                    <ul className="rows">
                        {rows.map((row, index) => (
                            <li key={row.key} className="form-stack py-3">
                                <p className="muted label-icon">
                                    <AppIcon name={icons[row.difference]} />
                                    {t(`posts.difference_${row.difference}` as Key)}
                                </p>
                                <div className="side-by-side">
                                    <Side title={here.purpose ?? t('posts.this_draft')} block={row.here} />
                                    <Side title={there.purpose ?? t('posts.original')} block={row.there} />
                                </div>
                                {editable && row.difference !== 'same' && (
                                    <Checkbox
                                        label={t('posts.take_change', { number: index + 1 })}
                                        checked={chosen.includes(row.key)}
                                        onChange={(event) =>
                                            setChosen(
                                                event.target.checked
                                                    ? [...chosen, row.key]
                                                    : chosen.filter((key) => key !== row.key),
                                            )
                                        }
                                    />
                                )}
                            </li>
                        ))}
                    </ul>
                    <ErrorText>{errors.keys ?? errors.blocks}</ErrorText>
                    {editable && differences.length > 0 && (
                        <Button icon="merge" busy={action.running === 'merge'}>
                            {t('posts.take_chosen', { count: chosen.length })}
                        </Button>
                    )}
                </Form>
            </section>
        </>
    );
}

Compare.layout = inApp((_, t) => ({ title: t('posts.compare_title') }));
