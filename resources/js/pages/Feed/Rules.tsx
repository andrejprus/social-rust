import { Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Card } from '../../components/feed/FeedCard';
import { RuleForm } from '../../components/feed/RuleForm';
import { RuleList } from '../../components/feed/RuleList';
import { CHANGED_RULES, ruleName, type Rule } from '../../components/feed/rules';
import type { FeedTab } from '../../components/feed/types';
import type { PostView } from '../../components/posts/types';
import { ForbiddenState } from '../../components/States';
import { Button, buttonClass, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import type { PersonSummary } from '../../types';
import { inApp } from '../../layouts/frames';

interface Props {
    rules: Rule[];
    conflicts: { kind: 'duplicate' | 'contradicts' | 'covered' | 'shadowed'; rule: number; with: number }[];
    merges: number[][];
    skipped: { count: number; posts: { id: string; author: PersonSummary; rule: number }[] };
    shown: { post: PostView | null } | null;
    off: boolean;
    authors: PersonSummary[];
    tabs: FeedTab[];
    gallerySizes: number[];
    today: string;
}

export default function FeedRules({
    rules,
    conflicts,
    merges,
    skipped,
    shown,
    off,
    authors,
    tabs,
    gallerySizes,
    today,
}: Props) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'session' | 'merge'>();
    const [editing, setEditing] = useState<Rule | null>(null);
    const quiet = { only: CHANGED_RULES, preserveScroll: true, preserveState: true };
    const number = (id: number) => rules.findIndex((rule) => rule.id === id) + 1;

    return (
        <>
            <h1 className="title-page">{t('feed.rules')}</h1>
            <p className="muted">{t('feed.rules_intro')}</p>
            <div className="card-body flex flex-wrap items-center justify-between gap-2">
                <span className="label-icon" role="status">
                    <AppIcon name={off ? 'pause' : 'filter'} />
                    {t(off ? 'feed.rules_off' : 'feed.rules_on')}
                </span>
                <Button
                    type="button"
                    variant="secondary"
                    icon={off ? 'play' : 'undo'}
                    busy={action.running === 'session'}
                    onClick={() =>
                        off
                            ? router.put('/feed/rules/session', {}, action.track('session', quiet))
                            : router.delete('/feed/rules/session', action.track('session', quiet))
                    }
                >
                    {t(off ? 'feed.rules_restore' : 'feed.rules_set_aside')}
                </Button>
            </div>
            {shown && (
                <section className="form-stack" aria-labelledby="shown">
                    <h2 id="shown" className="title-card label-icon">
                        <AppIcon name="reveal" />
                        {t('feed.rules_shown_once')}
                    </h2>
                    {shown.post ? <Card post={shown.post} /> : <ForbiddenState text={t('feed.linked_unavailable')} />}
                </section>
            )}
            <section className="card-body form-stack" aria-labelledby="rules">
                <h2 id="rules" className="title-card label-icon">
                    <AppIcon name="list-numbers" />
                    {t('feed.rules_list')}
                </h2>
                <RuleList rules={rules} onEdit={setEditing} />
                {conflicts.length > 0 && (
                    <ul className="form-stack" aria-label={t('feed.rules_conflicts')}>
                        {conflicts.map((conflict) => (
                            <li key={`${conflict.rule}-${conflict.with}`} className="status status-warn">
                                <AppIcon name="error" />
                                {t(`feed.conflict_${conflict.kind}`, {
                                    rule: number(conflict.rule),
                                    with: number(conflict.with),
                                })}
                            </li>
                        ))}
                    </ul>
                )}
                {merges.map((ids) => (
                    <div key={ids.join('-')} className="flex flex-wrap items-center justify-between gap-2">
                        <span className="label-icon">
                            <AppIcon name="merge" />
                            {t('feed.rules_mergeable', { numbers: ids.map(number).join(', ') })}
                        </span>
                        <Button
                            type="button"
                            variant="secondary"
                            icon="merge"
                            busy={action.running === 'merge'}
                            onClick={() =>
                                router.post('/feed/rules/merge', { rules: ids }, action.track('merge', quiet))
                            }
                        >
                            {t('feed.rules_merge')}
                        </Button>
                    </div>
                ))}
                <ErrorText>{merges.length > 0 ? errors.rules : undefined}</ErrorText>
            </section>
            <RuleForm
                key={editing?.id ?? 'new'}
                rule={editing}
                authors={authors}
                tabs={tabs}
                gallerySizes={gallerySizes}
                today={today}
                onDone={() => setEditing(null)}
            />
            <section className="card-body form-stack" aria-labelledby="skipped">
                <h2 id="skipped" className="title-card label-icon">
                    <AppIcon name="hide" />
                    {t('feed.rules_skipped', { count: skipped.count })}
                </h2>
                {skipped.posts.length === 0 && <p className="muted">{t('feed.rules_skipped_none')}</p>}
                <ul className="form-stack">
                    {skipped.posts.map((post) => {
                        const rule = rules.find((one) => one.id === post.rule);

                        return (
                            <li key={post.id} className="row flex-wrap">
                                <div className="min-w-0 flex-1 basis-48">
                                    <p className="font-semibold break-words">{post.author.name}</p>
                                    {rule && (
                                        <p className="muted break-words">
                                            {t('feed.rule_number', {
                                                number: number(rule.id),
                                                name: ruleName(rule, t),
                                            })}
                                        </p>
                                    )}
                                </div>
                                <Link
                                    href={`/feed/rules?show=${post.id}`}
                                    preserveScroll
                                    preserveState
                                    className={buttonClass('secondary')}
                                    aria-label={t('feed.rules_show_once_label', { name: post.author.name })}
                                >
                                    <AppIcon name="reveal" />
                                    {t('feed.rules_show_once')}
                                </Link>
                            </li>
                        );
                    })}
                </ul>
            </section>
            <Link href="/feed?tab=all" className={buttonClass('secondary')}>
                <AppIcon name="home" />
                {t('feed.to_everything')}
            </Link>
        </>
    );
}

FeedRules.layout = inApp((_, t) => ({ title: t('feed.rules') }));
