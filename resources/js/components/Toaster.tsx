import { useSyncExternalStore } from 'react';

import { useT } from '../lib/i18n';
import { dismissToast, toastStore } from '../lib/toast';
import { AppIcon } from './AppIcon';
import { IconButton } from './IconButton';
import { Button } from './ui';

export function Toaster() {
    const t = useT();
    const toasts = useSyncExternalStore(toastStore.subscribe, toastStore.read, toastStore.server);

    return (
        <div className="toaster" aria-live="polite">
            {toasts.map(({ id, message, kind, retry }) => (
                <div key={id} className={`toast toast-${kind}`}>
                    <AppIcon name={kind} />
                    <span className="min-w-0 flex-1">{t(message)}</span>
                    {retry && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="refresh"
                            onClick={() => {
                                dismissToast(id);
                                retry();
                            }}
                        >
                            {t('state.retry')}
                        </Button>
                    )}
                    <IconButton icon="clear" label={t('toast.dismiss')} align="end" onClick={() => dismissToast(id)} />
                </div>
            ))}
        </div>
    );
}
