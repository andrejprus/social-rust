import type { VisitOptions } from '@inertiajs/core';
import { useState } from 'react';

/** Which of the requests started from buttons is running, so that one shows its spinner. */
export function useAction<Name extends string | number = string>() {
    const [running, setRunning] = useState<Name | null>(null);

    return {
        running,
        track: (name: Name, options: VisitOptions = {}): VisitOptions => ({
            ...options,
            onStart: (visit) => {
                setRunning(name);
                return options.onStart?.(visit);
            },
            onFinish: (visit) => {
                setRunning(null);
                return options.onFinish?.(visit);
            },
        }),
    };
}
