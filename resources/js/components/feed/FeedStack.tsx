import { Link, router, useRemember } from '@inertiajs/react';
import { useId, useState } from 'react';

import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import { AppIcon } from '../AppIcon';
import { Skeleton } from '../Loading';
import { Menu, type MenuItem } from '../Menu';
import { Avatar, Button, buttonClass } from '../ui';
import { When } from '../When';
import type { Stacked, Version } from './types';

export type ChoiceKind = 'split' | 'prefer' | 'allow_copies' | 'expanded' | 'hide_shell';

export const choose = (kind: ChoiceKind, post: string, on = true) =>
    sendJson('PUT', '/feed/choices', { kind, post, on }).then(({ status }) => {
        if (status !== 200) throw new Error(String(status));
    });

/**
 * The repeats under a card: how many there are and from how many people, each with what its
 * author wrote beside it, and the ways to take the stack apart.
 */
export function FeedStack({ id: post, stack }: { id: string; stack: Stacked }) {
    const t = useT();
    const list = useId();
    const [open, setOpen] = useRemember(stack.expanded, `feed-stack:${post}`);
    const [busy, setBusy] = useState<string | null>(null);
    const failed = () => toast('feed.choice_failed', 'error');
    const toggle = () => {
        setOpen(!open);
        // Remembered quietly: the list is already as it should be.
        void choose('expanded', post, !open).catch(failed);
    };
    // Everything else changes which cards there are, so the list is read again.
    const decide = (kind: ChoiceKind, version: Version) => {
        setBusy(version.id);
        choose(kind, version.id)
            // Busy until the list shows what was decided.
            .then(
                () =>
                    new Promise<void>((done) =>
                        router.reload({ only: ['posts'], reset: ['posts'], onFinish: () => done() }),
                    ),
            )
            .catch(failed)
            .finally(() => setBusy(null));
    };
    const actions = (version: Version): MenuItem[] => [
        ...(version.shown
            ? []
            : [{ label: t('feed.stack_prefer'), icon: 'pin' as const, onSelect: () => decide('prefer', version) }]),
        { label: t('feed.stack_split'), icon: 'unpin', onSelect: () => decide('split', version) },
        ...(version.own
            ? []
            : [
                  {
                      label: t('feed.stack_copies', { name: version.author.name }),
                      icon: 'duplicate' as const,
                      onSelect: () => decide('allow_copies', version),
                  },
                  { label: t('feed.stack_hide'), icon: 'hide' as const, onSelect: () => decide('hide_shell', version) },
              ]),
    ];
    // Those not on the card are on the page all the same, and are kept current with it.
    const holds = stack.versions.filter((version) => !version.shown).map((version) => version.id);

    return (
        <div data-holds={holds.join(' ')} className="card-body form-stack">
            <Button
                type="button"
                variant="secondary"
                icon={open ? 'collapse' : 'expand'}
                aria-expanded={open}
                aria-controls={list}
                onClick={toggle}
            >
                {t('feed.stack_count', { count: stack.versions.length, people: stack.people })}
            </Button>
            {busy !== null && <Skeleton shape="post" />}
            <ul id={list} className="rows" hidden={!open}>
                {open &&
                    stack.versions.map((version) => (
                        <li key={version.id} className="row flex-wrap">
                            <Avatar user={version.author} className="avatar-small" />
                            <div className="min-w-0 flex-1">
                                <p className="chips">
                                    <span className="font-semibold break-words">{version.author.name}</span>
                                    {version.original && (
                                        <span className="status status-quiet">
                                            <AppIcon name="history" />
                                            {t('feed.stack_original')}
                                        </span>
                                    )}
                                    {version.shown && (
                                        <span className="status status-quiet">
                                            <AppIcon name="done" />
                                            {t('feed.stack_shown')}
                                        </span>
                                    )}
                                </p>
                                {version.note && <p className="break-words">{version.note}</p>}
                                {version.publishedAt && (
                                    <p className="muted text-sm">
                                        <When text="posts.published_on" at={version.publishedAt} time />
                                    </p>
                                )}
                            </div>
                            <Link
                                href={`/posts/${version.id}`}
                                className={buttonClass('secondary')}
                                aria-label={t('feed.open_post', { name: version.author.name })}
                            >
                                <AppIcon name="reveal" />
                                {t('posts.open')}
                            </Link>
                            <Menu
                                label={t('feed.stack_actions', { name: version.author.name })}
                                icon="expand"
                                busy={busy === version.id}
                                trigger={<AppIcon name="list" />}
                                triggerClass="control-button"
                                items={actions(version)}
                            />
                        </li>
                    ))}
            </ul>
        </div>
    );
}
