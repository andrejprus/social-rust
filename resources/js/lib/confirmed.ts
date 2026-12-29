import type { FormDataConvertible } from '@inertiajs/core';
import { router } from '@inertiajs/react';
import { useState } from 'react';

/**
 * A change the server makes only once the owner agrees: it is sent, and if the answer is a
 * warning the question is asked and the same change is sent again with the agreement.
 */
export function useConfirmed() {
    const [asking, setAsking] = useState<{ text: string; again: () => void } | null>(null);
    const [busy, setBusy] = useState(false);
    const send = (
        method: 'post' | 'put' | 'delete',
        url: string,
        data: Record<string, FormDataConvertible>,
        { onSuccess }: { onSuccess?: () => void } = {},
    ) => {
        const run = (confirmed: boolean) =>
            router.visit(url, {
                method,
                data: { ...data, confirmed },
                preserveScroll: true,
                // The page has to live on to ask the question a refusal brings.
                preserveState: true,
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onSuccess: () => {
                    setAsking(null);
                    onSuccess?.();
                },
                onError: (errors) =>
                    setAsking(errors.confirmed ? { text: errors.confirmed, again: () => run(true) } : null),
            });
        run(false);
    };

    return { asking, busy, send, close: () => setAsking(null) };
}
