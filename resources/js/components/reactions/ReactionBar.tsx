import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react';

import { useDismiss } from '../../lib/control';
import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import { IconButton } from '../IconButton';
import { Button } from '../ui';
import { ReactionGlyph, useSigns } from './ReactionGlyph';
import { ReactionPeople } from './ReactionPeople';
import { reactionKeys, type ReactionSummary } from './types';

/** How long a finger rests on the button before the whole row of signs opens. */
export const HOLD_MS = 500;
/** A finger that moved this far was not holding the button. */
const SLACK_PX = 10;
/** Counters beyond this many are folded away. */
export const SHOWN_COUNTS = 3;

/** What the bar shows while the server is asked: the reader's sign moved, numbers with it. */
export function guessed(held: ReactionSummary, key: string, on: boolean): ReactionSummary {
    const kept = held.mine.filter((mine) => mine !== key);
    const mine = on ? (held.multiple ? [...kept, key] : [key]) : kept;
    // The author of the post is shown apart and is not among the numbers.
    if (held.byAuthor) return { ...held, mine, author: mine };
    if (!held.counts) return { ...held, mine };

    const counts = new Map(held.counts.map((entry) => [entry.key, entry.count]));
    for (const gone of held.mine.filter((old) => !mine.includes(old))) counts.set(gone, (counts.get(gone) ?? 1) - 1);
    for (const added of mine.filter((fresh) => !held.mine.includes(fresh))) {
        counts.set(added, (counts.get(added) ?? 0) + 1);
    }
    const list = [...counts].filter(([, count]) => count > 0).map(([name, count]) => ({ key: name, count }));
    const people = (held.people ?? 0) + Number(mine.length > 0) - Number(held.mine.length > 0);

    return { ...held, mine, counts: list, people, marks: list.reduce((sum, entry) => sum + entry.count, 0) };
}

/** Reacting to one post or reply: a tap for the usual sign, a hold or a second button for all. */
export function ReactionBar({
    target,
    id,
    summary,
}: {
    target: 'post' | 'comment';
    id: string | number;
    summary: ReactionSummary;
}) {
    const t = useT();
    const signs = useSigns();
    const [held, setHeld] = useState(summary);
    const [open, setOpen] = useState(false);
    const [unfolded, setUnfolded] = useState(false);
    const [asking, setAsking] = useState<string | null>(null);
    const [popped, setPopped] = useState(false);
    const [pending, setPending] = useState(0);
    const confirmed = useRef(summary);
    const latest = useRef(0);
    // One request at a time, so the server hears them in the order they were made.
    const queue = useRef<Promise<unknown>>(Promise.resolve());
    const root = useRef<HTMLDivElement>(null);
    const quickButton = useRef<HTMLButtonElement>(null);
    const moreButton = useRef<HTMLDivElement>(null);
    const picker = useRef<HTMLDivElement>(null);
    const hold = useRef<{ timer: ReturnType<typeof setTimeout>; x: number; y: number } | null>(null);
    const opened = useRef(false);
    const address = `/reactions/${target}/${id}`;

    useEffect(() => {
        confirmed.current = summary;
        setHeld(summary);
    }, [summary]);

    const close = useCallback(() => setOpen(false), []);
    useDismiss(root, open, close);

    const options = () => [...(picker.current?.querySelectorAll<HTMLButtonElement>('button') ?? [])];
    useEffect(() => {
        if (!open) return;

        const all = options();
        (all.find((option) => option.getAttribute('aria-pressed') === 'true') ?? all[0])?.focus();
    }, [open]);

    const send = (key: string, on: boolean) => {
        const turn = ++latest.current;
        setHeld((current) => guessed(current, key, on));
        setPending((count) => count + 1);
        setPopped(on && held.animate);
        queue.current = queue.current
            .then(() => sendJson<ReactionSummary>('PUT', address, { key, on }, true))
            .then(({ status, data }) => {
                if (status !== 200 || !data) throw new Error();
                confirmed.current = data;
                // An answer overtaken by a newer tap would put back what was just changed.
                if (turn === latest.current) setHeld(data);
            })
            .catch(() => {
                if (turn === latest.current) setHeld(confirmed.current);
                toast('reactions.failed', 'error', () => send(key, on));
            })
            .finally(() => setPending((count) => count - 1));
    };

    const toggle = (key: string) => send(key, !held.mine.includes(key));
    const back = () => {
        setOpen(false);
        (moreButton.current?.querySelector('button') ?? quickButton.current)?.focus();
    };

    // The sign of the reader where they have one, else the one they like to give.
    const usual = held.mine.length === 1 ? held.mine[0]! : held.quick;
    const pressed = held.mine.includes(usual);

    const release = () => {
        if (hold.current) clearTimeout(hold.current.timer);
        hold.current = null;
    };
    useEffect(() => release, []);

    const holding = {
        onPointerDown: (event: PointerEvent) => {
            if (event.button !== 0) return;
            opened.current = false;
            release();
            hold.current = {
                x: event.clientX,
                y: event.clientY,
                timer: setTimeout(() => {
                    opened.current = true;
                    if (held.vibrate) navigator.vibrate?.(30);
                    setOpen(true);
                }, HOLD_MS),
            };
        },
        onPointerMove: (event: PointerEvent) => {
            const from = hold.current;
            if (from && Math.hypot(event.clientX - from.x, event.clientY - from.y) > SLACK_PX) {
                opened.current = true;
                release();
            }
        },
        onPointerUp: release,
        onPointerLeave: release,
        onPointerCancel: release,
        onContextMenu: (event: { preventDefault: () => void }) => event.preventDefault(),
    };

    const onPickerKey = (event: KeyboardEvent) => {
        const all = options();
        const at = all.indexOf(document.activeElement as HTMLButtonElement);
        const moves: Record<string, number> = {
            ArrowRight: (at + 1) % all.length,
            ArrowDown: (at + 1) % all.length,
            ArrowLeft: (at - 1 + all.length) % all.length,
            ArrowUp: (at - 1 + all.length) % all.length,
            Home: 0,
            End: all.length - 1,
        };
        if (event.key in moves) {
            event.preventDefault();
            all[moves[event.key]!]?.focus();
        } else if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            back();
        }
    };

    const counts = held.counts ?? [];
    const shown = unfolded ? counts : counts.slice(0, SHOWN_COUNTS);
    const label = signs.name;
    const offered: readonly string[] = held.offer ?? reactionKeys;
    const author = held.author ?? [];

    return (
        <div ref={root} className="reactions" data-noswipe aria-busy={pending > 0 || undefined}>
            <div className="reactions-row">
                <button
                    ref={quickButton}
                    type="button"
                    className={`reaction ${popped ? 'reaction-pop' : ''}`}
                    aria-pressed={pressed}
                    onAnimationEnd={() => setPopped(false)}
                    onClick={() => {
                        // The hold that opened the row, or slid off, is not also a tap.
                        if (opened.current) opened.current = false;
                        else toggle(usual);
                    }}
                    {...holding}
                >
                    <ReactionGlyph token={usual} named />
                    {label(usual)}
                </button>
                <div ref={moreButton}>
                    <IconButton
                        icon="react"
                        label={t('reactions.more')}
                        aria-expanded={open}
                        onClick={() => setOpen((was) => !was)}
                    />
                </div>
                {shown.map((entry) => (
                    <button
                        key={entry.key}
                        type="button"
                        className="reaction reaction-count"
                        aria-label={t('reactions.count_of', { name: label(entry.key), count: entry.count })}
                        onClick={() => setAsking(entry.key)}
                    >
                        <ReactionGlyph token={entry.key} />
                        {entry.count}
                    </button>
                ))}
                {counts.length > SHOWN_COUNTS && (
                    <Button
                        type="button"
                        variant="link"
                        icon={unfolded ? 'collapse' : 'expand'}
                        aria-expanded={unfolded}
                        onClick={() => setUnfolded(!unfolded)}
                    >
                        {unfolded
                            ? t('reactions.fewer')
                            : t('reactions.others', { count: counts.length - SHOWN_COUNTS })}
                    </Button>
                )}
                {((held.marks ?? 0) > 0 || held.hidden === 'choice') && (
                    <Button type="button" variant="link" icon="friends" onClick={() => setAsking('')}>
                        {held.people === null
                            ? t('reactions.who')
                            : t('reactions.totals', { people: held.people, marks: held.marks ?? 0 })}
                    </Button>
                )}
            </div>
            {author.length > 0 && (
                <p className="reactions-author">
                    {t('reactions.author')}
                    {author.map((key) => (
                        <span key={key} className="reaction-author">
                            <ReactionGlyph token={key} named />
                            {label(key)}
                        </span>
                    ))}
                </p>
            )}
            {held.hidden === 'vote' && <p className="muted text-sm">{t('reactions.after_vote')}</p>}
            {open && (
                <div
                    ref={picker}
                    role="group"
                    aria-label={t('reactions.choose')}
                    className="reaction-picker"
                    onKeyDown={onPickerKey}
                >
                    {offered.map((key, index) => (
                        <button
                            key={key}
                            type="button"
                            // One stop in the order of Tab; the arrows move within.
                            tabIndex={index === 0 ? 0 : -1}
                            className="reaction"
                            aria-pressed={held.mine.includes(key)}
                            onClick={() => {
                                toggle(key);
                                if (!held.multiple) back();
                            }}
                        >
                            <ReactionGlyph token={key} named />
                            {label(key)}
                        </button>
                    ))}
                </div>
            )}
            <ReactionPeople
                address={address}
                filter={asking}
                counts={held.counts}
                onFilter={setAsking}
                onClose={() => setAsking(null)}
            />
        </div>
    );
}
