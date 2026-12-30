import { useState } from 'react';

import type { NavItem } from '../types';
import { useLookup } from './lookup';
import { useEvery } from './poll';

export const TASKS_MS = 60_000;

/**
 * The open to-dos behind the header's counter. They are asked for again while a page stays open,
 * for members only; a page that arrives later brings its own, newer ones.
 */
export function useTasks(shared: NavItem[], member: boolean) {
    const lookup = useLookup();
    const [fresh, setFresh] = useState<{ from: NavItem[]; tasks: NavItem[] }>();
    useEvery(TASKS_MS, async () => {
        if (!member) return;
        const { tasks } = await lookup.get<{ tasks: NavItem[] }>('/navigation/tasks');
        setFresh({ from: shared, tasks });
    });

    return fresh?.from === shared ? fresh.tasks : shared;
}
