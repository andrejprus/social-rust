import type { Key } from '../../lib/i18n';
import type { IconName } from '../AppIcon';
import type { FeedTab } from './types';

export type RuleKind = 'word' | 'gallery' | 'attachments' | 'domain';

export interface Rule {
    id: number;
    kind: RuleKind;
    value: string;
    action: 'hide' | 'keep';
    field: 'body' | 'title';
    caseSensitive: boolean;
    wholeWord: boolean;
    includeQuotes: boolean;
    exceptAuthor: number | null;
    exceptName: string | null;
    until: string | null;
    ended: boolean;
    pausedTabs: FeedTab[];
    enabled: boolean;
}

export const ruleIcons: Record<RuleKind, IconName> = {
    word: 'quote',
    gallery: 'album',
    attachments: 'photo',
    domain: 'link',
};

/** What a rule is called in a list: its words or what it looks for. */
export function ruleName(rule: Rule, t: (key: Key, values?: Record<string, string | number>) => string): string {
    switch (rule.kind) {
        case 'word':
            return t(rule.field === 'title' ? 'feed.rule_name_title' : 'feed.rule_name_word', {
                words: rule.value.split('\n').join(', '),
            });
        case 'gallery':
            return t('feed.rule_name_gallery', { count: Number(rule.value) });
        case 'attachments':
            return t('feed.rule_name_attachments');
        case 'domain':
            return t('feed.rule_name_domain', { domain: rule.value });
    }
}

/** A stored rule as the server takes it back. */
export const ruleData = (rule: Rule) => ({
    kind: rule.kind,
    value: rule.value,
    action: rule.action,
    field: rule.field,
    case_sensitive: rule.caseSensitive,
    whole_word: rule.wholeWord,
    include_quotes: rule.includeQuotes,
    except_author: rule.exceptAuthor,
    until: rule.until ?? '',
    paused_tabs: rule.pausedTabs,
    enabled: rule.enabled,
});

/** What a change to the rules can alter on their screen; the rest stays as it is. */
export const CHANGED_RULES = ['rules', 'conflicts', 'merges', 'skipped', 'shown', 'off', 'status', 'navigation'];
