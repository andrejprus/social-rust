import type { Key } from '../../lib/i18n';

/** Why a scheduled post did not go out, as a sentence. */
const problems: Record<string, Key> = {
    author: 'schedule.problem_author',
    content: 'schedule.problem_content',
    media: 'schedule.problem_media',
    audience: 'schedule.problem_audience',
    overdue: 'schedule.problem_overdue',
    failed: 'schedule.problem_failed',
    stuck: 'schedule.problem_stuck',
    coauthor: 'schedule.problem_coauthor',
    ended: 'schedule.problem_ended',
};

export const scheduleProblem = (problem: string): Key => problems[problem] ?? 'schedule.problem_failed';
