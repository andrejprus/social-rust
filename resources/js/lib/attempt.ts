import { useRef } from 'react';

import { eventId } from './insights';

/**
 * One id for one intention: it stays while the answer is unknown, so that sending again after a
 * lost connection does the thing once, and is given up once the server has answered.
 */
export function useAttempt() {
    const id = useRef<string | null>(null);

    return {
        take: () => (id.current ??= eventId()),
        settle: () => {
            id.current = null;
        },
    };
}
