import { router } from '@inertiajs/react';
import { useSyncExternalStore } from 'react';

import { useT } from '../lib/i18n';
import { dismissToast, toastStore } from '../lib/toast';
import { useSlowVisit } from '../lib/visits';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { Spinner } from './Loading';
import { Button } from './ui';

export function Toaster() {
    const t = useT();
    const toasts = useSyncExternalStore(toastStore.subscribe, toastStore.read, toastStore.server);
    const slow = useSlowVisit();

    return (
        <div className="toaster" aria-live="polite">
            {slow && (
                <div className="toast toast-wait">
                    <Spinner />
                    <span className="min-w-0 flex-1">{t('visit.slow')}</span>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="clear"
                        onClick={() => router.cancelAll({ async: false, prefetch: false })}
                    >
                        {t('common.cancel')}
                    </Button>
                </div>
            )}
            {toasts.map(({ id, message, kind, retry, action }) => (
                <div key={id} className={`toast toast-${kind}`}>
                    <AppIcon name={kind} />
                    <span className="min-w-0 flex-1">{t(message)}</span>
                    {retry && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon={action?.icon ?? 'refresh'}
                            onClick={() => {
                                dismissToast(id);
                                retry();
                            }}
                        >
                            {t(action?.label ?? 'state.retry')}
                        </Button>
                    )}
                    <IconButton
                        icon="clear"
                        label={t('toast.dismiss')}
                        align="end"
                        side="top"
                        onClick={() => dismissToast(id)}
                    />
                </div>
            ))}
        </div>
    );
}
