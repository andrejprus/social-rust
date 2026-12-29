import { Link, router } from '@inertiajs/react';
import { useState } from 'react';

import { useT } from '../../lib/i18n';
import { toast } from '../../lib/toast';
import { Button, buttonClass } from '../ui';
import { AppIcon } from '../AppIcon';
import type { Promotion } from './types';

/** The question whether a branch may become a post of its own, and where it stands. */
export function PromotionPanel({ promotion, onAnswered }: { promotion: Promotion; onAnswered: () => void }) {
    const t = useT();
    const [sending, setSending] = useState<boolean | null>(null);
    const answer = (accept: boolean) => {
        setSending(accept);
        router.patch(
            `/promotion-requests/${promotion.request}`,
            { accept },
            {
                preserveScroll: true,
                preserveState: true,
                only: ['thread'],
                onSuccess: onAnswered,
                onError: (errors) => {
                    const why = errors.comment ? 'comments.branch_too_long' : 'comments.state_failed';
                    toast(errors.accept ? 'comments.branch_changed' : why, 'error');
                    onAnswered();
                },
                onFinish: () => setSending(null),
            },
        );
    };

    if (promotion.request !== null) {
        return (
            <div role="group" aria-label={t('comments.consent_title')} className="alert-info">
                <span>{t('comments.consent_text')}</span>
                <Button type="button" icon="check" busy={sending === true} onClick={() => answer(true)}>
                    {t('comments.consent_accept')}
                </Button>
                <Button
                    type="button"
                    variant="secondary"
                    icon="clear"
                    busy={sending === false}
                    onClick={() => answer(false)}
                >
                    {t('comments.consent_decline')}
                </Button>
            </div>
        );
    }
    if (promotion.draft) {
        return (
            <p>
                <Link href={`/posts/${promotion.draft}/edit`} className={buttonClass('secondary')}>
                    <AppIcon name="edit" />
                    {t('comments.draft_made')}
                </Link>
            </p>
        );
    }
    const state = promotion.declined
        ? t('comments.consent_declined')
        : promotion.waiting
          ? t('comments.consent_waiting')
          : promotion.agreed
            ? t('comments.consent_given')
            : null;

    return state === null ? null : <p className="muted">{state}</p>;
}
