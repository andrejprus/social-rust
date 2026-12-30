import { router } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Checkbox, RadioGroup } from '../Choice';
import { ConfirmDialog } from '../Dialog';
import { Form } from '../Form';
import { IconButton } from '../IconButton';
import { Select } from '../Select';
import { Button, ErrorText, Field } from '../ui';
import { When } from '../When';
import type { PollAnswer, PollBlock, PollState } from './types';

/** A poll in a post: what it asks, the vote of the reader and the result. */
export function PollCard({ block, post }: { block: PollBlock; post?: string }) {
    const state = post ? block.state : undefined;

    return state ? <Running block={block} post={post!} state={state} /> : <Asked block={block} />;
}

/** What is asked, where nobody votes: in a draft, a sample or an earlier version. */
function Asked({ block }: { block: PollBlock }) {
    return (
        <section className="post-poll">
            <p className="font-semibold">{block.question}</p>
            {block.hint && <p className="muted">{block.hint}</p>}
            <Options block={block} />
        </section>
    );
}

function Options({ block }: { block: PollBlock }) {
    return (
        <ul className="poll-options">
            {block.options.map((option) => (
                <li key={option.key}>
                    {option.url && <img src={option.url} alt={option.alt || option.label} className="poll-picture" />}
                    <span>{option.label}</span>
                </li>
            ))}
        </ul>
    );
}

function Running({ block, post, state }: { block: PollBlock; post: string; state: PollState }) {
    const t = useT();
    const [changing, setChanging] = useState(false);
    const action = useAction<'withdraw'>();
    const address = `/posts/${post}/polls/${block.key}/ballot`;
    const labels = new Map(block.options.map((option) => [option.key, option.label]));
    const chosen = (answer: PollAnswer) => {
        const label = labels.get(answer.option) ?? '';
        if (answer.rank !== null) return `${answer.rank}. ${label}`;

        return answer.value !== null ? `${label}: ${answer.value}` : label;
    };
    const mine = state.mine;
    const summary = mine
        ? mine.abstain
            ? t('poll.abstained')
            : [...mine.answers]
                  .sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0))
                  .map(chosen)
                  .join(', ')
        : null;
    const voting = state.canVote && (!mine || changing);

    return (
        <section className="post-poll" aria-label={block.question}>
            {!voting && (
                <>
                    <p className="font-semibold">{block.question}</p>
                    {block.hint && <p className="muted">{block.hint}</p>}
                </>
            )}
            <p className="muted label-icon">
                <AppIcon name={state.closed ? 'lock' : 'pending'} />
                {state.closed ? (
                    t('poll.closed')
                ) : state.closesAt ? (
                    <When text="poll.closes_at" at={state.closesAt} time />
                ) : (
                    t('poll.open')
                )}
            </p>

            {voting ? (
                <Vote block={block} address={address} mine={mine} chosen={chosen} onDone={() => setChanging(false)} />
            ) : (
                <>
                    {!state.results && <Options block={block} />}
                    {summary && <p role="status">{t('poll.your_vote', { choice: summary })}</p>}
                </>
            )}
            {state.canVote && mine && !changing && (
                <div className="flex flex-wrap gap-2">
                    <Button type="button" variant="secondary" icon="edit" onClick={() => setChanging(true)}>
                        {t('poll.change')}
                    </Button>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="undo"
                        busy={action.running === 'withdraw'}
                        onClick={() => router.delete(address, action.track('withdraw', { preserveScroll: true }))}
                    >
                        {t('poll.withdraw')}
                    </Button>
                </div>
            )}
            {changing && (
                <Button type="button" variant="secondary" icon="clear" onClick={() => setChanging(false)}>
                    {t('common.cancel')}
                </Button>
            )}

            {state.hidden ? (
                <p className="muted label-icon">
                    <AppIcon name="lock" />
                    {t('poll.results_later')}
                </p>
            ) : (
                state.results && <Results block={block} results={state.results} />
            )}
            {(state.added?.length ?? 0) > 0 && <Added block={block} post={post} added={state.added!} />}
            {state.canAdd && <Addition post={post} poll={block.key} />}
        </section>
    );
}

function Vote({
    block,
    address,
    mine,
    chosen,
    onDone,
}: {
    block: PollBlock;
    address: string;
    mine: PollState['mine'];
    chosen: (answer: PollAnswer) => string;
    onDone: () => void;
}) {
    const t = useT();
    const action = useAction<'vote'>();
    const [abstain, setAbstain] = useState(mine?.abstain ?? false);
    const [answers, setAnswers] = useState<PollAnswer[]>(mine?.answers ?? []);
    const [confirming, setConfirming] = useState(false);
    const [error, setError] = useState<string>();
    const found = (option: string) => answers.find((answer) => answer.option === option);
    const answer = (option: string, next: Partial<PollAnswer> | null) =>
        setAnswers([
            ...answers.filter((it) => it.option !== option),
            ...(next ? [{ option, rank: null, value: null, ...next }] : []),
        ]);
    const most = block.max_choices ?? block.options.length;
    const low = block.scale_min ?? 1;
    const high = block.scale_max ?? 5;
    const steps = Array.from({ length: high - low + 1 }, (_, at) => low + at);
    const ranks = Array.from({ length: Math.min(most, block.options.length) }, (_, at) => at + 1);

    const review = () => {
        if (!abstain && answers.length === 0) return setError(t('poll.choose_something'));
        setError(undefined);
        setConfirming(true);
    };
    const cast = () =>
        router.put(
            address,
            { abstain, answers: abstain ? [] : answers.map((it) => ({ ...it })) },
            action.track('vote', {
                preserveScroll: true,
                onSuccess: () => {
                    setConfirming(false);
                    onDone();
                },
                onError: (errors) => {
                    setConfirming(false);
                    setError(Object.values(errors)[0]);
                },
            }),
        );
    const summary = abstain
        ? t('poll.abstain')
        : [...answers]
              .sort((a, b) => (a.rank ?? 0) - (b.rank ?? 0))
              .map(chosen)
              .join(', ');

    return (
        <>
            <Form
                title={block.question}
                level={3}
                intro={block.hint ? <p className="muted">{block.hint}</p> : undefined}
                onSubmit={review}
            >
                <fieldset className="form-stack" disabled={abstain}>
                    <legend className="sr-only">{t('poll.options')}</legend>
                    {block.mode === 'single' && (
                        <RadioGroup
                            label={t('poll.pick_one')}
                            name={`poll-${block.key}`}
                            value={answers[0]?.option ?? ''}
                            options={block.options.map((option) => ({ value: option.key, label: option.label }))}
                            onChange={(option) => setAnswers([{ option, rank: null, value: null }])}
                        />
                    )}
                    {block.mode === 'multiple' && (
                        <>
                            <p className="label">{t('poll.pick_up_to', { count: most })}</p>
                            {block.options.map((option) => (
                                <Checkbox
                                    key={option.key}
                                    label={option.label}
                                    checked={found(option.key) !== undefined}
                                    disabled={!found(option.key) && answers.length >= most}
                                    onChange={(event) => answer(option.key, event.target.checked ? {} : null)}
                                />
                            ))}
                        </>
                    )}
                    {block.mode === 'ranked' &&
                        block.options.map((option) => (
                            <Select
                                key={option.key}
                                label={t('poll.rank_of', { option: option.label })}
                                icon="list-numbers"
                                value={String(found(option.key)?.rank ?? '')}
                                options={[
                                    { value: '', label: t('poll.no_rank'), icon: 'clear' },
                                    ...ranks.map((rank) => ({
                                        value: String(rank),
                                        label: String(rank),
                                        icon: 'list-numbers' as const,
                                    })),
                                ]}
                                onChange={(rank) => answer(option.key, rank ? { rank: Number(rank) } : null)}
                            />
                        ))}
                    {block.mode === 'scale' &&
                        block.options.map((option) => (
                            <Select
                                key={option.key}
                                label={t('poll.rate', { option: option.label })}
                                icon="polls"
                                value={String(found(option.key)?.value ?? '')}
                                options={[
                                    { value: '', label: t('poll.no_step'), icon: 'clear' },
                                    ...steps.map((step) => ({
                                        value: String(step),
                                        label: String(step),
                                        icon: 'polls' as const,
                                    })),
                                ]}
                                onChange={(value) => answer(option.key, value ? { value: Number(value) } : null)}
                            />
                        ))}
                </fieldset>
                {block.options.some((option) => option.url) && <Options block={block} />}
                <Checkbox
                    label={t('poll.abstain')}
                    checked={abstain}
                    onChange={(event) => setAbstain(event.target.checked)}
                />
                <ErrorText>{error}</ErrorText>
                <Button icon="check" busy={action.running === 'vote'}>
                    {t('poll.vote')}
                </Button>
            </Form>
            <ConfirmDialog
                open={confirming}
                title={t('poll.confirm_title')}
                text={t('poll.confirm_text', { choice: summary })}
                confirmLabel={t('poll.confirm')}
                icon="check"
                variant="primary"
                busy={action.running === 'vote'}
                onConfirm={cast}
                onClose={() => setConfirming(false)}
            />
        </>
    );
}

function Results({ block, results }: { block: PollBlock; results: NonNullable<PollState['results']> }) {
    const t = useT();
    const lines = new Map(results.lines.map((line) => [line.option, line]));
    const span = (block.scale_max ?? 5) - (block.scale_min ?? 1) || 1;
    const columns: Key[] =
        block.mode === 'ranked'
            ? ['poll.points', 'poll.firsts']
            : block.mode === 'scale'
              ? ['poll.average', 'poll.ratings']
              : ['poll.votes', 'poll.share'];
    const topScore = Math.max(1, ...results.lines.map((line) => line.score));

    return (
        <>
            <div className="table-scroll" tabIndex={0} role="group" aria-label={t('poll.results')}>
                <table className="poll-results">
                    <caption>
                        {t('poll.of_voters', { count: results.voters })}
                        {results.abstained > 0 && ` ${t('poll.abstentions', { count: results.abstained })}`}
                    </caption>
                    <thead>
                        <tr>
                            <th scope="col">{t('poll.answer')}</th>
                            {columns.map((column) => (
                                <th key={column} scope="col">
                                    {t(column)}
                                </th>
                            ))}
                        </tr>
                    </thead>
                    <tbody>
                        {block.options.map((option) => {
                            const line = lines.get(option.key);
                            if (!line) return null;
                            const average = line.averageTenths === null ? null : line.averageTenths / 10;
                            const filled =
                                block.mode === 'ranked'
                                    ? (line.score / topScore) * 100
                                    : block.mode === 'scale'
                                      ? (((average ?? 0) - (block.scale_min ?? 1)) / span) * 100
                                      : line.percent;

                            return (
                                <tr key={option.key}>
                                    <th scope="row">
                                        <span>{option.label}</span>
                                        {line.leading && (
                                            <span className="status status-quiet">
                                                <AppIcon name={line.tied ? 'compare' : 'done'} />
                                                {t(line.tied ? 'poll.tied' : 'poll.leading')}
                                            </span>
                                        )}
                                        <progress
                                            className="progress"
                                            max={100}
                                            value={Math.max(0, Math.min(100, filled))}
                                            aria-hidden="true"
                                        />
                                    </th>
                                    <td>
                                        {block.mode === 'ranked'
                                            ? line.score
                                            : block.mode === 'scale'
                                              ? (average?.toFixed(1) ?? '-')
                                              : line.votes}
                                    </td>
                                    <td>
                                        {block.mode === 'ranked'
                                            ? line.firsts
                                            : block.mode === 'scale'
                                              ? line.votes
                                              : `${line.percent}%`}
                                    </td>
                                </tr>
                            );
                        })}
                    </tbody>
                </table>
            </div>
            {results.quorum && (
                <p className="muted label-icon">
                    <AppIcon name={results.quorum.reached ? 'done' : 'pending'} />
                    {t(results.quorum.reached ? 'poll.quorum_reached' : 'poll.quorum_missing', {
                        taken: results.quorum.taken,
                        needed: results.quorum.needed,
                    })}
                </p>
            )}
        </>
    );
}

/** The author's hold over what others put into their question. */
function Added({ block, post, added }: { block: PollBlock; post: string; added: string[] }) {
    const t = useT();
    const action = useAction<'remove'>();
    const [removing, setRemoving] = useState<{ key: string; label: string } | null>(null);
    const offered = block.options.filter((option) => added.includes(option.key));

    return (
        <>
            <p className="label">{t('poll.added_by_voters')}</p>
            <ul className="poll-options">
                {offered.map((option) => (
                    <li key={option.key}>
                        <span className="min-w-0 flex-1 break-words">{option.label}</span>
                        <IconButton
                            icon="delete"
                            label={t('poll.remove_option', { option: option.label })}
                            onClick={() => setRemoving(option)}
                        />
                    </li>
                ))}
            </ul>
            <ConfirmDialog
                open={removing !== null}
                title={t('poll.remove_title')}
                text={t('poll.remove_text', { option: removing?.label ?? '' })}
                confirmLabel={t('poll.remove_confirm')}
                icon="delete"
                busy={action.running === 'remove'}
                onConfirm={() =>
                    router.delete(
                        `/posts/${post}/polls/${block.key}/options/${removing?.key}`,
                        action.track('remove', { preserveScroll: true, onFinish: () => setRemoving(null) }),
                    )
                }
                onClose={() => setRemoving(null)}
            />
        </>
    );
}

function Addition({ post, poll }: { post: string; poll: string }) {
    const t = useT();
    const action = useAction<'add'>();
    const [label, setLabel] = useState('');
    const [error, setError] = useState<string>();

    return (
        <Form
            title={t('poll.suggest_title')}
            level={3}
            onSubmit={() =>
                router.post(
                    `/posts/${post}/polls/${poll}/options`,
                    { label },
                    action.track('add', {
                        preserveScroll: true,
                        onSuccess: () => {
                            setLabel('');
                            setError(undefined);
                        },
                        onError: (errors) => setError(Object.values(errors)[0]),
                    }),
                )
            }
        >
            <Field
                label={t('poll.new_option')}
                icon="edit"
                maxLength={100}
                value={label}
                error={error}
                onChange={(event) => setLabel(event.target.value)}
            />
            <Button variant="secondary" icon="create" busy={action.running === 'add'}>
                {t('poll.add_option')}
            </Button>
        </Form>
    );
}
