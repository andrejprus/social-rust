import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Switch } from '../Choice';
import { ConfirmDialog } from '../Dialog';
import { IconButton } from '../IconButton';
import { SortableList } from '../SortableList';
import { ErrorText } from '../ui';
import { When } from '../When';
import { CHANGED_RULES, ruleData, ruleIcons, ruleName, type Rule } from './rules';

/** The rules in the order they are tried, each with what can be done to it. */
export function RuleList({ rules, onEdit }: { rules: Rule[]; onEdit: (rule: Rule) => void }) {
    const t = useT();
    const action = useAction<'order' | 'remove' | number>();
    const { errors } = usePage().props;
    const [removing, setRemoving] = useState<Rule | null>(null);
    const quiet = { only: CHANGED_RULES, preserveScroll: true, preserveState: true };

    if (rules.length === 0) return <p className="muted">{t('feed.rules_none')}</p>;

    return (
        <>
            <p className="muted">{t('feed.rules_order_hint')}</p>
            <SortableList
                label={t('feed.rules_list')}
                items={rules}
                keyOf={(rule) => String(rule.id)}
                nameOf={(rule) => ruleName(rule, t)}
                disabled={action.running === 'order'}
                onReorder={(next) =>
                    // Shown at once; a refusal puts the order back.
                    router
                        .optimistic<{ rules: Rule[] }>(() => ({ rules: next }))
                        .put('/feed/rules/order', { rules: next.map((rule) => rule.id) }, action.track('order', quiet))
                }
            >
                {(rule, index) => (
                    <div className="min-w-0 flex-1">
                        <p className="label-icon break-words">
                            <AppIcon name={ruleIcons[rule.kind]} />
                            {t('feed.rule_number', { number: index + 1, name: ruleName(rule, t) })}
                        </p>
                        <p className="chips">
                            <span className={rule.action === 'keep' ? 'status status-ok' : 'status status-quiet'}>
                                <AppIcon name={rule.action === 'keep' ? 'reveal' : 'hide'} />
                                {t(`feed.rule_action_${rule.action}`)}
                            </span>
                            {rule.exceptName && (
                                <span className="status status-quiet">
                                    <AppIcon name="star" />
                                    {t('feed.rule_except_name', { name: rule.exceptName })}
                                </span>
                            )}
                            {rule.pausedTabs.map((tab) => (
                                <span key={tab} className="status status-quiet">
                                    <AppIcon name="pause" />
                                    {t('feed.rule_paused_tab', { tab: t(`feed.tab_${tab}`) })}
                                </span>
                            ))}
                            {rule.ended && (
                                <span className="status status-warn">
                                    <AppIcon name="clock" />
                                    {t('feed.rule_ended')}
                                </span>
                            )}
                        </p>
                        {rule.until && !rule.ended && (
                            <p className="muted">
                                <When text="feed.rule_until_day" at={`${rule.until}T12:00:00Z`} />
                            </p>
                        )}
                        <div className="flex flex-wrap items-center gap-2">
                            <Switch
                                label={t('feed.rule_enabled')}
                                aria-label={t('feed.rule_enabled_named', { name: ruleName(rule, t) })}
                                checked={rule.enabled}
                                disabled={action.running === rule.id}
                                onChange={(event) => {
                                    const enabled = event.target.checked;
                                    router
                                        .optimistic<{ rules: Rule[] }>((props) => ({
                                            rules: props.rules.map((one) =>
                                                one.id === rule.id ? { ...one, enabled } : one,
                                            ),
                                        }))
                                        .put(
                                            `/feed/rules/${rule.id}`,
                                            {
                                                ...ruleData(rule),
                                                until: rule.ended ? '' : (rule.until ?? ''),
                                                enabled,
                                            },
                                            action.track(rule.id, quiet),
                                        );
                                }}
                            />
                            <IconButton
                                icon="edit"
                                label={t('feed.rule_edit_named', { name: ruleName(rule, t) })}
                                onClick={() => onEdit(rule)}
                            />
                            <IconButton
                                icon="delete"
                                label={t('feed.rule_remove_named', { name: ruleName(rule, t) })}
                                onClick={() => setRemoving(rule)}
                            />
                        </div>
                    </div>
                )}
            </SortableList>
            <ErrorText>{errors.rules}</ErrorText>
            <ConfirmDialog
                open={removing !== null}
                title={t('feed.rule_remove_title')}
                text={removing ? t('feed.rule_remove_text', { name: ruleName(removing, t) }) : ''}
                confirmLabel={t('feed.rule_remove')}
                icon="delete"
                busy={action.running === 'remove'}
                onClose={() => setRemoving(null)}
                onConfirm={() =>
                    router.delete(`/feed/rules/${removing!.id}`, {
                        ...action.track('remove', quiet),
                        onSuccess: () => setRemoving(null),
                    })
                }
            />
        </>
    );
}
