import type { useConfirmed } from '../lib/confirmed';
import { useT } from '../lib/i18n';
import { ConfirmDialog } from './Dialog';

/** The question a change waits for. */
export function Confirmation({ of }: { of: ReturnType<typeof useConfirmed> }) {
    const t = useT();

    return (
        <ConfirmDialog
            open={of.asking !== null}
            title={t('confirm.title')}
            text={of.asking?.text ?? ''}
            confirmLabel={t('confirm.agree')}
            icon="check"
            variant="primary"
            busy={of.busy}
            onClose={of.close}
            onConfirm={() => of.asking?.again()}
        />
    );
}
