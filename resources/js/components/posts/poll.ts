/** What the screens do with a poll, matched to what the server keeps. */

import { freshKey } from './blocks';
import type { PollBlock } from './types';

export const MAX_OPTIONS = 20;

/** How long a poll can stay open, in hours. */
export const durations = [1, 6, 24, 72, 168, 336, 720];

export const emptyPoll = (): Omit<PollBlock, 'type' | 'key'> => ({
    question: '',
    mode: 'single',
    scale_min: 1,
    scale_max: 5,
    closes_in_hours: 168,
    options: [
        { key: freshKey(), label: '' },
        { key: freshKey(), label: '' },
    ],
});

/** Wordings that differ only in letter case or spacing are one answer. */
export const normalized = (label: string) => label.trim().split(/\s+/).join(' ').toLocaleLowerCase();

/** The answers worded like an earlier one, which publishing merges into it. */
export function repeated(options: PollBlock['options']): Set<string> {
    const seen = new Set<string>();

    return new Set(
        options.flatMap((option) => {
            const wording = normalized(option.label);
            if (!wording) return [];
            if (seen.has(wording)) return [option.key];
            seen.add(wording);

            return [];
        }),
    );
}
