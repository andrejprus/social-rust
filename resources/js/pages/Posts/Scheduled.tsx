import { Link, router, usePage, usePoll } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon } from '../../components/AppIcon';
import { Checkbox, Switch } from '../../components/Choice';
import { Form } from '../../components/Form';
import { ScheduledActions } from '../../components/posts/ScheduledActions';
import { Select } from '../../components/Select';
import { BACKGROUND } from '../../lib/poll';
import { Button, EmptyState, ErrorText } from '../../components/ui';
import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { inPosts } from '../../layouts/frames';

export interface QueuedPost {
    id: string;
    excerpt: string;
    version: number;
    scheduledAt: string;
    zone: string;
    date: string;
    time: string;
    problem: string | null;
    stuck: boolean;
}

/** The intervals a batch is moved by, in minutes. */
const shifts: { minutes: number; label: Key }[] = [
    { minutes: 60, label: 'schedule.shift_hour_later' },
    { minutes: -60, label: 'schedule.shift_hour_earlier' },
    { minutes: 24 * 60, label: 'schedule.shift_day_later' },
    { minutes: -24 * 60, label: 'schedule.shift_day_earlier' },
    { minutes: 7 * 24 * 60, label: 'schedule.shift_week_later' },
];

/** How often the queue is read again while something waits in it. */
const POLL = 30_000;

export default function Scheduled({ queue, paused }: { queue: QueuedPost[]; paused: boolean }) {
    const t = useT();
    const { errors } = usePage().props;
    const action = useAction<'shift' | 'pause'>();
    const [chosen, setChosen] = useState<string[]>([]);
    const [by, setBy] = useState(String(shifts[0].minutes));
    // Posts that went out meanwhile leave the list by themselves.
    const marked = chosen.filter((id) => queue.some((post) => post.id === id));

    usePoll(POLL, { only: ['queue', 'paused'], headers: BACKGROUND }, { autoStart: true });

    const pause = (on: boolean) => {
        const options = action.track('pause', { preserveScroll: true, preserveState: true });
        if (on) router.put('/posts/queue-pause', {}, options);
        else router.delete('/posts/queue-pause', options);
    };

    return (
        <>
            <section className="card-body form-stack" aria-label={t('schedule.queue')}>
                <Switch
                    label={t('schedule.pause')}
                    icon="pause"
                    checked={paused}
                    disabled={action.running !== null}
                    onChange={(event) => pause(event.target.checked)}
                />
                <p className="muted">{t(paused ? 'schedule.paused_text' : 'schedule.running_text')}</p>
            </section>

            {queue.length === 0 ? (
                <EmptyState icon="calendar" title={t('schedule.empty_title')} text={t('schedule.empty_text')} />
            ) : (
                <>
                    <ol className="rows card-body">
                        {queue.map((post) => (
                            <li key={post.id} className="form-stack py-3">
                                <div className="flex flex-wrap items-center gap-2">
                                    <Checkbox
                                        label={t('schedule.choose')}
                                        checked={marked.includes(post.id)}
                                        onChange={(event) =>
                                            setChosen(
                                                event.target.checked
                                                    ? [...marked, post.id]
                                                    : marked.filter((id) => id !== post.id),
                                            )
                                        }
                                    />
                                    <Link href={`/posts/${post.id}`} className="link min-w-0 flex-1 break-words">
                                        {post.excerpt || t('posts.no_words')}
                                    </Link>
                                    {post.stuck && (
                                        <span className="status status-danger">
                                            <AppIcon name="error" />
                                            {t('schedule.stuck')}
                                        </span>
                                    )}
                                </div>
                                <ScheduledActions
                                    post={post.id}
                                    version={post.version}
                                    planned={{
                                        at: post.scheduledAt,
                                        zone: post.zone,
                                        date: post.date,
                                        time: post.time,
                                        problem: post.problem,
                                    }}
                                />
                            </li>
                        ))}
                    </ol>
                    <section className="card-body form-stack">
                        <Form
                            title={t('schedule.shift_title')}
                            icon="move"
                            onSubmit={() =>
                                router.post(
                                    '/posts/schedule/shift',
                                    { ids: marked, minutes: Number(by) },
                                    action.track('shift', {
                                        preserveScroll: true,
                                        preserveState: true,
                                        onSuccess: () => setChosen([]),
                                    }),
                                )
                            }
                        >
                            <Select
                                label={t('schedule.shift_by')}
                                icon="clock"
                                value={by}
                                options={shifts.map((shift) => ({
                                    value: String(shift.minutes),
                                    label: t(shift.label),
                                    icon: 'clock',
                                }))}
                                onChange={setBy}
                            />
                            <p className="muted">{t('schedule.shift_chosen', { count: marked.length })}</p>
                            <ErrorText>{errors.minutes}</ErrorText>
                            <Button icon="move" busy={action.running === 'shift'} disabled={marked.length === 0}>
                                {t('schedule.shift')}
                            </Button>
                        </Form>
                    </section>
                </>
            )}
        </>
    );
}

Scheduled.layout = inPosts((_, t) => t('posts.scheduled'));
