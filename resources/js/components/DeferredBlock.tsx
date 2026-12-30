import { Deferred, router } from '@inertiajs/react';
import { useState, type ReactNode } from 'react';

import { useT } from '../lib/i18n';
import { Skeleton } from './Loading';
import { ErrorState } from './States';

/**
 * A block whose prop the page asks for after it is shown: a skeleton until it arrives, and a way
 * to ask again where reading it failed.
 */
export function DeferredBlock({
    name,
    children,
}: {
    /** The page prop the block waits for. */
    name: string;
    children: () => ReactNode;
}) {
    const [retrying, setRetrying] = useState(false);
    const t = useT();
    const loading = <Skeleton shape="list" />;

    return (
        <Deferred
            data={name}
            fallback={loading}
            rescue={
                retrying ? (
                    loading
                ) : (
                    <ErrorState
                        text={t('pagination.load_failed')}
                        onRetry={() =>
                            router.reload({
                                only: [name],
                                onStart: () => setRetrying(true),
                                onFinish: () => setRetrying(false),
                            })
                        }
                    />
                )
            }
        >
            {children}
        </Deferred>
    );
}
