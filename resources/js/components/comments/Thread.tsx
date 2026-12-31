import { InfiniteScroll, Link, router, usePage, useRemember, WhenVisible } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';

import { useT } from '../../lib/i18n';
import { useLatched } from '../../lib/loading';
import { BACKGROUND } from '../../lib/poll';
import { showWords } from '../../lib/quote';
import { getJson, sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import { AppIcon } from '../AppIcon';
import { ConfirmDialog } from '../Dialog';
import { Pending, Skeleton } from '../Loading';
import { Menu, type MenuItem } from '../Menu';
import { ErrorState } from '../States';
import { Button, buttonClass } from '../ui';
import { When } from '../When';
import { Composer, selectionWithin } from './Composer';
import { Checkbox } from '../Choice';
import { EditReply } from './EditReply';
import { LinkDialog } from './LinkDialog';
import { NoteDialog, type Noting } from './NoteDialog';
import { PromotionPanel } from './PromotionPanel';
import { Reply } from './Reply';
import { ThreadSettings } from './ThreadSettings';
import {
    anchorOf,
    type Branch,
    type Mark,
    type Picked,
    type ReplyView,
    type ThreadMeta,
    type ThreadProps,
    type FollowChoice,
} from './types';

const PROPS = ['thread', 'roots'];
/** Replies read are reported together, this long after the last one. */
const REPORT_AFTER = 1500;
const unchosen: FollowChoice = { muted: false, following: false, untilSolved: false, notifyOutcome: false };

/** Asks for the thread again, from its first page. */
const refresh = (address: string, data: Record<string, string> = {}, options: object = {}) =>
    router.get(address, data, {
        only: PROPS,
        reset: ['roots'],
        preserveState: true,
        preserveScroll: true,
        replace: true,
        ...options,
    });

/** Collects what has been read and reports it in one request. */
function useReadReport(post: string) {
    const waiting = useRef<number[]>([]);
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

    const flush = useCallback(() => {
        const ids = waiting.current.splice(0, 100);
        if (ids.length === 0) return;

        // Lost reports only leave a reply marked new for one more visit.
        void sendJson('PUT', `/posts/${post}/comment-reads`, { ids }, true).catch(() => {});
    }, [post]);

    useEffect(
        () => () => {
            clearTimeout(timer.current);
            flush();
        },
        [flush],
    );

    return useCallback(
        (id: number) => {
            waiting.current.push(id);
            clearTimeout(timer.current);
            timer.current = setTimeout(flush, REPORT_AFTER);
        },
        [flush],
    );
}

interface Target {
    /** `0` is the post itself. */
    parent: number;
}

export function Discussion({ post }: { post: string }) {
    const t = useT();

    return (
        <section className="thread form-stack" aria-labelledby="replies-title">
            <WhenVisible
                data={PROPS}
                fallback={
                    <div className="card-body form-stack">
                        <h2 id="replies-title" className="title-card label-icon">
                            <AppIcon name="messages" />
                            {t('comments.title')}
                        </h2>
                        <Skeleton shape="thread" />
                    </div>
                }
            >
                <Thread post={post} />
            </WhenVisible>
        </section>
    );
}

function Thread({ post }: { post: string }) {
    const t = useT();
    const { thread, roots } = usePage<ThreadProps>().props;
    const [retrying, setRetrying] = useState(false);
    // What had happened while the reader was away is noted once, as the thread arrives: what
    // they read during this visit must not make a first visit look like a return.
    const [away, setAway] = useState<Away | null | undefined>(undefined);
    const address = `/posts/${post}`;
    if (away === undefined && thread) {
        setAway(
            thread.returning && thread.unread > 0
                ? { new: thread.unreadNew, edited: thread.unread - thread.unreadNew }
                : null,
        );
    }

    if (!thread || !roots) {
        return (
            <div className="card-body">
                <h2 id="replies-title" className="sr-only">
                    {t('comments.title')}
                </h2>
                <ErrorState
                    text={t('comments.load_failed')}
                    onRetry={() => {
                        setRetrying(true);
                        router.reload({ only: PROPS, reset: ['roots'], onFinish: () => setRetrying(false) });
                    }}
                />
                {retrying && <Skeleton shape="thread" />}
            </div>
        );
    }

    return <Branches post={post} address={address} meta={thread} branches={roots.data} away={away ?? null} />;
}

/** What was new and edited when a reader came back to the thread. */
interface Away {
    new: number;
    edited: number;
}

function Branches({
    post,
    address,
    meta,
    away,
    branches,
}: {
    post: string;
    address: string;
    meta: ThreadMeta;
    away: Away | null;
    branches: Branch[];
}) {
    const t = useT();
    const report = useReadReport(post);
    const [target, setTarget] = useRemember<Target | null>(null, `composer:${post}`);
    const [drafts, setDrafts] = useRemember<number[]>([], `drafts:${post}`);
    const [folds, setFolds] = useRemember<Record<number, boolean>>({}, `folds:${post}`);
    const [extra, setExtra] = useState<Record<number, ReplyView[]>>({});
    // Where the replies below one go on, where more of them than one answer holds.
    const [further, setFurther] = useState<Record<number, number | null>>({});
    // Hidden or shown again since the page was read.
    const [put, setPut] = useState<Record<number, boolean>>({});
    const [fetching, setFetching] = useState<number | null>(null);
    const [failed, setFailed] = useState<number | null>(null);
    const [alone, setAlone] = useState<number | null>(null);
    const [marked, setMarked] = useState<number[]>([]);
    const [picked, setPicked] = useState<Picked | null>(null);
    const [editing, setEditing] = useState<number | null>(null);
    const [configuring, setConfiguring] = useState(false);
    const [choices, setChoices] = useState<Record<number, FollowChoice>>({});
    const [noting, setNoting] = useState<Noting | null>(null);
    const [linking, setLinking] = useState<number | null>(null);
    const [doomed, setDoomed] = useState<number | null>(null);
    const [deleting, setDeleting] = useState(false);
    const [looking, setLooking] = useState(false);
    const [refused, setRefused] = useState(false);
    const [asking, setAsking] = useState(false);
    const waiting = useLatched(asking);
    const { rescuedProps } = usePage();
    const current = useRef<number | null>(null);
    const brought = useRef<number | null>(null);
    const container = useRef<HTMLDivElement>(null);
    const pickedUp = useCallback(() => setPicked(null), []);

    // A fresh thread from the server replaces what was fetched or noted beside it. A further page
    // of branches leaves the thread as it was.
    useEffect(() => {
        setExtra({});
        setFurther({});
        setPut({});
        setMarked([]);
        setChoices({});
    }, [meta]);

    /** Asks for the thread again, in the order it is being read. */
    const reload = useCallback(
        (data: Record<string, string> = {}, options: object = {}) =>
            refresh(
                address,
                { order: meta.order, ...data },
                { onStart: () => setAsking(true), onFinish: () => setAsking(false), ...options },
            ),
        [address, meta.order],
    );

    /** Brings a reply into view: unfolded if it is here, asked for by its address if not. */
    const jump = useCallback(
        (id: number) => {
            const show = () => {
                const element = document.getElementById(anchorOf(id));
                if (!element) return false;

                current.current = id;
                element.scrollIntoView({ block: 'center' });
                element.focus({ preventScroll: true });

                return true;
            };
            if (show()) return;

            const nodes = new Map(branches.flatMap((held) => held.nodes).map((node) => [node.id, node]));
            const above: Record<number, boolean> = {};
            for (let at = nodes.get(id)?.parentId; at; at = nodes.get(at)?.parentId) above[at] = false;
            if (!nodes.has(id)) {
                // One asked for again is brought into view again.
                brought.current = null;
                reload({ focus: String(id) }, { preserveScroll: false });

                return;
            }
            setFolds((all) => ({ ...all, ...above }));
            setAlone(null);
            requestAnimationFrame(show);
        },
        [branches, reload, setFolds],
    );

    // The reply an address names, or the one just written, is brought into view once.
    const shown = meta.written ?? meta.focus;
    useEffect(() => {
        if (!shown) brought.current = null;
        // One just written is waited for: its branch comes with the next answer.
        const here = branches.some((held) => held.nodes.some((node) => node.id === shown));
        if (!shown || brought.current === shown || waiting || !here) return;

        brought.current = shown;
        jump(shown);
    }, [shown, branches, waiting, jump]);

    const open = (parent: number, quote: Picked | null = null) => {
        setTarget({ parent });
        setPicked(quote);
    };
    const collapse = (parent: number, kept: boolean) => {
        setTarget(null);
        setDrafts((list) => [...list.filter((id) => id !== parent), ...(kept ? [parent] : [])]);
    };

    const load = async (id: number) => {
        setFetching(id);
        setFailed(null);
        const held = [...branches.flatMap((branch) => branch.nodes), ...Object.values(extra).flat()];
        const known = new Set(held.map((node) => node.id));
        const gathered: ReplyView[] = [];
        let after = further[id] ?? null;
        // A stretch the page holds already is passed over for the one that follows it.
        do {
            const query = new URLSearchParams({ order: meta.order });
            if (after !== null) query.set('after', String(after));
            const answer = await getJson<{ nodes: ReplyView[]; next: number | null }>(
                `/comments/${id}/branch?${query}`,
                BACKGROUND,
            ).catch(() => null);
            if (answer?.status !== 200 || !answer.data) {
                setFetching(null);
                setFailed(id);

                return;
            }
            gathered.push(...answer.data.nodes);
            after = answer.data.next;
        } while (after !== null && gathered.every((node) => known.has(node.id)));
        setFetching(null);
        setFurther((all) => ({ ...all, [id]: after }));
        setExtra((all) => {
            const before = all[id] ?? [];
            const fresh = gathered.filter((node) => !before.some((other) => other.id === node.id));

            return { ...all, [id]: [...before, ...fresh] };
        });
    };

    /** Which replies inside a branch are folded is kept with the account. */
    const keepFolded = (held: Branch, id: number, closed: boolean) => {
        const inside = new Set(held.folded);
        for (const node of held.nodes) {
            if (folds[node.id] === true) inside.add(node.id);
            if (folds[node.id] === false) inside.delete(node.id);
        }
        if (closed) inside.add(id);
        else inside.delete(id);
        inside.delete(held.id);
        const failed = () => toast('comments.state_failed', 'error', () => keepFolded(held, id, closed));
        void sendJson('PUT', `/threads/${held.id}/state`, { folded: [...inside] }).then(
            ({ status }) => status !== 200 && failed(),
            failed,
        );
    };

    const putAway = (id: number, hidden: boolean) => {
        setPut((all) => ({ ...all, [id]: hidden }));
        const back = () => {
            setPut((all) => ({ ...all, [id]: !hidden }));
            toast('comments.state_failed', 'error', () => putAway(id, hidden));
        };
        void sendJson(hidden ? 'PUT' : 'DELETE', `/comments/${id}/hidden`, {}).then(
            ({ status }) => status !== 200 && back(),
            back,
        );
    };

    /** How a whole branch is left is kept with the account. */
    const keep = (root: number, view: 'open' | 'closed') => {
        const back = () => {
            setFolds((all) => ({ ...all, [root]: view === 'open' }));
            toast('comments.state_failed', 'error');
        };
        void sendJson('PUT', `/threads/${root}/state`, { view }).then(({ status }) => status !== 200 && back(), back);
    };

    const markBranch = (root: number) => {
        setMarked((list) => [...list, root]);
        const undo = () => {
            setMarked((list) => list.filter((id) => id !== root));
            toast('comments.state_failed', 'error', () => markBranch(root));
        };
        void sendJson('PUT', `/threads/${root}/read`, {}).then(({ status }) => status !== 200 && undo(), undo);
    };

    const nextUnread = async () => {
        setLooking(true);
        const query = new URLSearchParams({ order: meta.order });
        if (current.current) query.set('after', String(current.current));
        const answer = await getJson<{ id: number | null }>(`${address}/next-unread?${query}`).catch(() => null);
        setLooking(false);
        if (answer?.status !== 200 || !answer.data) toast('comments.load_failed', 'error');
        else if (answer.data.id === null) toast('comments.no_unread');
        else jump(answer.data.id);
    };

    const configure = (change: { open_root: number }) =>
        router.patch(`${address}/thread-settings`, change, {
            preserveScroll: true,
            preserveState: true,
            only: ['thread'],
            onSuccess: () => reload(),
            onError: () => toast('comments.state_failed', 'error'),
        });

    /** A change of what is said about a reply; the thread is read again with it. */
    const curate = (method: 'put' | 'delete' | 'post', url: string, data?: Record<string, number>) =>
        router.visit(url, {
            method,
            data,
            preserveScroll: true,
            preserveState: true,
            only: ['thread'],
            onSuccess: () => reload(),
            onError: (errors) => {
                const long = errors.comment === t('comments.branch_too_long');
                toast(long ? 'comments.branch_too_long' : 'comments.state_failed', 'error');
            },
        });

    const choiceOf = (root: number, held: FollowChoice | null | undefined) => choices[root] ?? held ?? unchosen;

    const whole = choiceOf(0, meta.follow);

    /** Shown as chosen at once; put back if the server does not take it. */
    const choose = (root: number, next: FollowChoice) => {
        setChoices((held) => ({ ...held, [root]: next }));
        const back = () => {
            setChoices((held) => Object.fromEntries(Object.entries(held).filter(([key]) => key !== String(root))));
            toast('comments.state_failed', 'error');
        };
        router.put(
            `${address}/follow`,
            {
                root,
                mode: next.muted ? 'mute' : next.following ? 'follow' : 'none',
                until_solved: next.untilSolved,
                notify_outcome: next.notifyOutcome,
            },
            {
                preserveScroll: true,
                preserveState: true,
                only: ['thread'],
                onSuccess: () => reload(),
                onError: back,
                onHttpException: back,
                onNetworkError: back,
            },
        );
    };

    const copy = (id: number) => {
        const url = new URL(`/comments/${id}`, window.location.origin).href;
        Promise.resolve()
            .then(() => navigator.clipboard.writeText(url))
            .then(
                () => toast('handle.copied'),
                () => toast('handle.copy_failed', 'error'),
            );
    };

    /** Moves to the start of the branch after or before the one the reader is in. */
    const step = (by: 1 | -1) => {
        const all = [...(container.current?.querySelectorAll<HTMLElement>('[data-branch]') ?? [])];
        const held = all.findIndex((branch) => branch.contains(document.activeElement));
        const at =
            held >= 0 ? held : all.findIndex((branch) => branch.querySelector(`#${anchorOf(current.current ?? 0)}`));
        const next = all[by > 0 ? at + 1 : Math.max(at - 1, 0)];
        const first = next?.querySelector<HTMLElement>('.reply');
        if (!first) return false;

        current.current = Number(first.id.replace('comment-', ''));
        first.scrollIntoView({ block: 'start' });
        first.focus({ preventScroll: true });

        return true;
    };

    // J and K move between branches from anywhere on the page, not only from inside them.
    const keys = useRef<(event: KeyboardEvent) => void>(() => {});
    keys.current = (event) => {
        const element = event.target instanceof Element ? event.target : null;
        const typing = element?.closest('input, textarea, select, [contenteditable=true], [role=menu], dialog');
        const busy = typing || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey;
        const key = event.key.toLowerCase();
        if (!meta.keys || busy || (key !== 'j' && key !== 'k')) return;

        if (step(key === 'j' ? 1 : -1)) event.preventDefault();
    };
    useEffect(() => {
        const pressed = (event: KeyboardEvent) => keys.current(event);
        window.addEventListener('keydown', pressed);

        return () => window.removeEventListener('keydown', pressed);
    }, []);

    const branch = (held: Branch) => {
        const known = new Map<number, ReplyView>();
        for (const node of held.nodes) known.set(node.id, node);
        // What is added is visited too, so a reply opened inside an opened one is found.
        for (const id of known.keys()) {
            for (const node of extra[id] ?? []) {
                if (!known.has(node.id)) known.set(node.id, node);
            }
        }
        const children = new Map<number, ReplyView[]>();
        const tops: ReplyView[] = [];
        for (const node of [...known.values()].sort((a, b) =>
            meta.order === 'newest_first' ? b.id - a.id : a.id - b.id,
        )) {
            if (node.parentId !== null && known.has(node.parentId)) {
                children.set(node.parentId, [...(children.get(node.parentId) ?? []), node]);
            } else {
                tops.push(node);
            }
        }
        const present = (node: ReplyView): number =>
            (children.get(node.id) ?? []).reduce((sum, child) => sum + (child.gone ? 0 : 1) + present(child), 0);
        // A muted branch draws no attention to what is new in it.
        const read = marked.includes(held.id) || choiceOf(held.id, held.follow).muted;
        const talk = meta.between !== null;

        const render = (node: ReplyView): ReactNode => {
            const under = children.get(node.id) ?? [];
            const isRoot = node.id === held.id;
            const folded = folds[node.id] ?? (isRoot ? held.view === 'closed' : held.folded.includes(node.id));
            const hiddenByReader = put[node.id] ?? node.hidden;
            const hidden = talk ? 0 : Math.max(0, node.replies - present(node));
            const unread = read ? null : node.unread;
            const fold = (closed: boolean) => {
                setFolds((all) => ({ ...all, [node.id]: closed }));
                if (isRoot) keep(held.id, closed ? 'closed' : 'open');
                else keepFolded(held, node.id, closed);
                if (!closed && hidden > 0) void load(node.id);
            };
            const name = node.anonymous ? t('comments.anonymous_name') : (node.author?.name ?? '');
            const items: MenuItem[] = [{ label: t('comments.permalink'), icon: 'link', onSelect: () => copy(node.id) }];
            if (node.parentId !== null) {
                items.push({ label: t('comments.to_parent'), icon: 'move-up', onSelect: () => jump(node.parentId!) });
            }
            if (node.depth > 1) {
                items.push({ label: t('comments.to_root'), icon: 'back', onSelect: () => jump(held.id) });
            }
            // After the closing time one branch may still be answered.
            const answerable = meta.closed === null || meta.openRoot === held.id;
            if (answerable) {
                items.push({
                    label: t('comments.quote_reply'),
                    icon: 'quote',
                    onSelect: () => {
                        const body = document.querySelector(`#${anchorOf(node.id)} [data-reply-body]`);
                        const text = selectionWithin(body) || node.body;
                        open(node.id, { source: node.id, text, short: false });
                    },
                });
            }
            const above = node.parentId === null ? undefined : known.get(node.parentId);
            const toSelf =
                (node.own && above?.own) ||
                (node.author?.handle != null && node.author.handle === above?.author?.handle);
            if (!node.anonymous && node.replyingTo?.name && !toSelf) {
                items.push({
                    label: t('comments.conversation'),
                    icon: 'messages',
                    onSelect: () => reload({ between: `${node.id}.${node.replyingTo!.id}` }),
                });
            }
            if (under.length > 0 || node.replies > 0) {
                items.push({
                    label: t(folded ? 'comments.unfold' : 'comments.hide_replies'),
                    icon: folded ? 'expand' : 'collapse',
                    onSelect: () => fold(!folded),
                });
            }
            if (isRoot && branches.length > 1) {
                items.push({
                    label: t(alone === held.id ? 'comments.all_branches' : 'comments.focus_branch'),
                    icon: 'filter',
                    onSelect: () => setAlone(alone === held.id ? null : held.id),
                });
            }
            if (isRoot) {
                items.push({
                    label: t('comments.mark_branch'),
                    icon: 'list-check',
                    onSelect: () => markBranch(held.id),
                });
            }
            const marked = (kind: Mark['kind']) => node.marks.some((mark) => mark.kind === kind && !mark.earlier);
            const root = known.get(held.id);
            // Who asked a question looks after its answers, as the post author does.
            const asks = meta.postAuthor || root?.own === true;
            if (meta.postAuthor && node.own && !node.anonymous) {
                const pinned = marked('pinned');
                items.push({
                    label: t(pinned ? 'comments.unpin' : 'comments.pin'),
                    icon: pinned ? 'unpin' : 'pin',
                    onSelect: () => curate(pinned ? 'delete' : 'put', `/comments/${node.id}/pin`),
                });
            }
            // A reply read by fewer than the question cannot answer it for them.
            if (root?.question && !isRoot && asks) {
                const solution = marked('solution');
                if (solution || node.private === root.private) {
                    items.push({
                        label: t(solution ? 'comments.unsolve' : 'comments.solve'),
                        icon: 'success',
                        onSelect: () => curate(solution ? 'delete' : 'put', `/comments/${node.id}/solution`),
                    });
                }
                const clear = marked('clarification');
                items.push({
                    label: t(clear ? 'comments.unclarify' : 'comments.clarify'),
                    icon: 'about',
                    onSelect: () => curate(clear ? 'delete' : 'put', `/comments/${node.id}/clarification`),
                });
            }
            if (isRoot && node.question && node.solved && asks) {
                items.push({
                    label: t('comments.reopen'),
                    icon: 'undo',
                    onSelect: () => curate('delete', `/comments/${node.id}/solution`),
                });
            }
            if (root?.question && !isRoot && node.own) {
                items.push({
                    label: t('comments.justify'),
                    icon: 'edit',
                    onSelect: () => setNoting({ comment: node.id, kind: 'justification', note: '' }),
                });
            }
            if (meta.editor) {
                const note = node.marks.find((mark) => mark.kind === 'editorial')?.note ?? '';
                items.push({
                    label: t('comments.editorial'),
                    icon: 'rules',
                    onSelect: () => setNoting({ comment: node.id, kind: 'editorial', note }),
                });
            }
            if (isRoot) {
                const choice = choiceOf(held.id, held.follow);
                items.push({
                    label: t(choice.following ? 'comments.unfollow_branch' : 'comments.follow_branch'),
                    icon: 'follow',
                    onSelect: () => choose(held.id, { ...unchosen, following: !choice.following }),
                });
                if (choice.following && node.question) {
                    items.push({
                        label: t(choice.untilSolved ? 'comments.follow_always' : 'comments.follow_until_solved'),
                        icon: 'success',
                        onSelect: () => choose(held.id, { ...choice, untilSolved: !choice.untilSolved }),
                    });
                    items.push({
                        label: t(choice.notifyOutcome ? 'comments.outcome_off' : 'comments.outcome_on'),
                        icon: 'notifications',
                        onSelect: () => choose(held.id, { ...choice, notifyOutcome: !choice.notifyOutcome }),
                    });
                }
                items.push({
                    label: t(choice.muted ? 'comments.unmute_branch' : 'comments.mute_branch'),
                    icon: 'mute',
                    onSelect: () => choose(held.id, { ...unchosen, muted: !choice.muted }),
                });
                items.push({
                    label: t('discussions.this_branch'),
                    icon: 'search',
                    href: `/discussions?post=${post}&root=${held.id}`,
                });
            }
            if (node.author?.handle && !node.anonymous) {
                items.push({
                    label: t('discussions.this_writer'),
                    icon: 'user',
                    href: `/discussions?post=${post}&by=${node.author.handle}`,
                });
            }
            if (isRoot && meta.postAuthor && !node.gone && !node.private && !held.promotion?.draft) {
                items.push({
                    label: t('comments.promote'),
                    icon: 'posts',
                    onSelect: () => curate('post', `/comments/${held.id}/promotion-requests`),
                });
            }
            if (isRoot && meta.postAuthor && branches.length > 1) {
                items.push({ label: t('comments.link'), icon: 'link', onSelect: () => setLinking(node.id) });
            }
            if (isRoot && meta.settings) {
                const kept = meta.settings.openRoot === held.id;
                items.push({
                    label: t(kept ? 'comments.close_with_rest' : 'comments.keep_open'),
                    icon: kept ? 'lock' : 'reply',
                    onSelect: () => configure({ open_root: kept ? 0 : held.id }),
                });
            }
            if (node.own) {
                // Taking back stays open once replying has ended; rewriting does not.
                if (answerable) {
                    items.push({ label: t('comments.edit'), icon: 'edit', onSelect: () => setEditing(node.id) });
                }
                items.push({ label: t('comments.delete'), icon: 'delete', onSelect: () => setDoomed(node.id) });
            } else if (!node.gone && !hiddenByReader) {
                items.push({ label: t('comments.hide_one'), icon: 'hide', onSelect: () => putAway(node.id, true) });
            }

            return (
                <li key={node.id}>
                    <Reply
                        reply={node}
                        unread={unread}
                        items={items}
                        canReply={answerable}
                        onReply={() => open(node.id)}
                        onSeen={report}
                        onJump={jump}
                        hidden={hiddenByReader}
                        onUnhide={() => putAway(node.id, false)}
                        onUnlink={
                            meta.postAuthor
                                ? (other) => curate('delete', `/comment-links/${node.id}/${other}`)
                                : undefined
                        }
                        onSource={() => {
                            if (node.quote?.source) return jump(node.quote.source);

                            const source = document.querySelector<HTMLElement>('[data-post-text]');
                            if (source && !showWords(source, node.quote?.text ?? '')) {
                                source.scrollIntoView({ block: 'center' });
                            }
                        }}
                    >
                        {editing === node.id ? (
                            <EditReply
                                reply={node}
                                onClose={() => setEditing(null)}
                                onDone={() => {
                                    setEditing(null);
                                    reload({ written: String(node.id) });
                                }}
                            />
                        ) : (
                            <p data-reply-body className="whitespace-pre-wrap break-words">
                                {node.body}
                            </p>
                        )}
                    </Reply>
                    {target?.parent === node.id && answerable ? (
                        <Composer
                            post={post}
                            parent={node}
                            meta={meta}
                            picked={picked}
                            onPick={pickedUp}
                            onDone={(written) => {
                                collapse(node.id, false);
                                reload(written ? { written: String(written) } : {});
                            }}
                            onCollapse={(kept) => collapse(node.id, kept)}
                            onShowNew={() => reload()}
                            autoFocus
                        />
                    ) : (
                        drafts.includes(node.id) &&
                        answerable && (
                            <Button type="button" variant="link" icon="edit" onClick={() => open(node.id)}>
                                {t('comments.continue')}
                            </Button>
                        )
                    )}
                    {folded && node.replies > 0 ? (
                        <p className="reply-more">
                            <Button type="button" variant="link" icon="expand" onClick={() => fold(false)}>
                                {t('comments.show_replies', { count: node.replies })}
                            </Button>
                            {!read && node.newBelow > 0 && (
                                <span className="status unread-mark">
                                    <span aria-hidden="true" className="unread-dot" />
                                    {t('comments.new_inside', { count: node.newBelow })}
                                </span>
                            )}
                        </p>
                    ) : (
                        <>
                            {under.length > 0 && (
                                <ul
                                    className={`replies ${node.depth >= 6 ? 'replies-flat' : node.depth >= 3 ? 'replies-narrow' : ''}`}
                                    aria-label={t('comments.replies_to', { name })}
                                >
                                    {under.map(render)}
                                </ul>
                            )}
                            {(hidden > 0 || fetching === node.id || failed === node.id) && (
                                <div className="reply-more">
                                    <Pending
                                        busy={fetching === node.id}
                                        label={t('comments.loading')}
                                        error={failed === node.id ? t('comments.load_failed') : undefined}
                                        onRetry={() => void load(node.id)}
                                    >
                                        <Button
                                            type="button"
                                            variant="link"
                                            icon="expand"
                                            onClick={() => {
                                                if (isRoot) keep(held.id, 'open');
                                                void load(node.id);
                                            }}
                                        >
                                            {t('comments.show_more', { count: hidden })}
                                        </Button>
                                    </Pending>
                                </div>
                            )}
                            {(under.length > 1 || (isRoot && under.length > 0)) && !node.gone && (
                                <p className="reply-end muted">
                                    <Button type="button" variant="link" icon="move-up" onClick={() => jump(node.id)}>
                                        {t('comments.end_of', { name })}
                                    </Button>
                                </p>
                            )}
                        </>
                    )}
                </li>
            );
        };

        return (
            <li key={held.id} data-branch className="card-body form-stack">
                {(choiceOf(held.id, held.follow).following || choiceOf(held.id, held.follow).muted) && (
                    <p className="muted label-icon">
                        <AppIcon name={choiceOf(held.id, held.follow).muted ? 'mute' : 'follow'} />
                        {t(choiceOf(held.id, held.follow).muted ? 'comments.muted' : 'comments.following')}
                    </p>
                )}
                {held.promotion && <PromotionPanel promotion={held.promotion} onAnswered={() => reload()} />}
                <ul className="form-stack">{tops.map(render)}</ul>
                {held.position !== null && (
                    <Button type="button" variant="link" icon="history" onClick={() => jump(held.position!)}>
                        {t('comments.continue_at')}
                    </Button>
                )}
            </li>
        );
    };

    // A page the server could not read comes back without the branches, named as rescued.
    const broken = refused || (rescuedProps?.includes('roots') ?? false);
    const narrowed = meta.focus !== null || meta.between !== null || meta.missing;
    const orders = [
        ['chronological', 'move-down', 'comments.oldest'],
        ['newest_first', 'move-up', 'comments.newest'],
    ] as const;
    const list = alone === null ? branches : branches.filter((held) => held.id === alone);

    return (
        <div ref={container} className="stack">
            <header className="card-body form-stack">
                <h2 id="replies-title" className="title-card label-icon">
                    <AppIcon name="messages" />
                    {t('comments.count', { count: meta.total })}
                </h2>
                <div className="flex flex-wrap items-center gap-2">
                    <Menu
                        label={t('comments.order')}
                        icon="filter"
                        trigger={t(meta.order === 'newest_first' ? 'comments.newest' : 'comments.oldest')}
                        triggerClass="btn btn-secondary"
                        items={orders.map(([value, icon, label]) => ({
                            label: t(label),
                            icon,
                            current: meta.order === value ? 'true' : undefined,
                            onSelect: () => reload({ order: value }),
                        }))}
                    />
                    {meta.authorFirst !== null && (
                        <Button type="button" variant="secondary" icon="user" onClick={() => jump(meta.authorFirst!)}>
                            {t('comments.author_first')}
                        </Button>
                    )}
                    {meta.unread > 0 && (
                        <Button
                            type="button"
                            variant="secondary"
                            icon="expand"
                            busy={looking}
                            onClick={() => void nextUnread()}
                        >
                            {t('comments.next_unread')}
                        </Button>
                    )}
                    {list.length > 1 && (
                        <>
                            <Button type="button" variant="secondary" icon="move-up" onClick={() => step(-1)}>
                                {t('comments.previous_branch')}
                            </Button>
                            <Button type="button" variant="secondary" icon="move-down" onClick={() => step(1)}>
                                {t('comments.next_branch')}
                            </Button>
                        </>
                    )}
                    {alone !== null && (
                        <Button type="button" variant="secondary" icon="clear" onClick={() => setAlone(null)}>
                            {t('comments.all_branches')}
                        </Button>
                    )}
                </div>
                {meta.keys && meta.total > 1 && <p className="muted hidden lg:block">{t('comments.shortcuts')}</p>}
                {narrowed && (
                    <div role="status" className="alert-info">
                        <span>
                            {meta.missing
                                ? t('comments.linked_missing')
                                : meta.between
                                  ? t('comments.conversation_of', {
                                        one: meta.between[0] ?? '',
                                        two: meta.between[1] ?? '',
                                    })
                                  : t('comments.linked_shown')}
                        </span>
                        <Button type="button" variant="link" icon="list" onClick={() => reload()}>
                            {t('comments.show_all')}
                        </Button>
                    </div>
                )}
                {meta.settings && (
                    <div>
                        <Button type="button" variant="secondary" icon="settings" onClick={() => setConfiguring(true)}>
                            {t('comments.settings')}
                        </Button>
                    </div>
                )}
                {meta.closed === 'not_yet' && meta.opensAt && (
                    <p className="muted label-icon">
                        <AppIcon name="clock" />
                        <When text="comments.opens_at" at={meta.opensAt} time />
                    </p>
                )}
                {meta.closed === null && meta.closesAt && (
                    <p className="muted label-icon">
                        <AppIcon name="clock" />
                        <When text="comments.closes_at" at={meta.closesAt} time />
                    </p>
                )}
                <div className="flex flex-wrap items-center gap-2">
                    <Link href={`/discussions?post=${post}`} className={buttonClass('secondary')}>
                        <AppIcon name="filter" />
                        {t('discussions.filter_replies')}
                    </Link>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="follow"
                        aria-pressed={whole.following}
                        onClick={() => choose(0, { ...unchosen, following: !whole.following })}
                    >
                        {t(whole.following ? 'comments.unfollow_thread' : 'comments.follow_thread')}
                    </Button>
                    {whole.following && (
                        <Checkbox
                            label={t('comments.outcome_thread')}
                            icon="notifications"
                            checked={whole.notifyOutcome}
                            onChange={(event) => choose(0, { ...whole, notifyOutcome: event.target.checked })}
                        />
                    )}
                </div>
                {meta.asked !== null && (
                    <div className="alert-info">
                        <span>{t('comments.consent_text')}</span>
                        <Button type="button" variant="link" icon="reply" onClick={() => jump(meta.asked!)}>
                            {t('comments.consent_show')}
                        </Button>
                    </div>
                )}
                {away && (
                    <p role="status" className="alert-info">
                        {t('comments.away', { new: away.new, edited: away.edited })}
                    </p>
                )}
                {meta.pinned && (
                    <div className="reply-pinned">
                        <Button type="button" variant="link" icon="pin" onClick={() => jump(meta.pinned!.id)}>
                            {t('comments.pinned_by', { name: meta.pinned.name ?? t('comments.anonymous_name') })}
                        </Button>
                        <p className="muted break-words">{meta.pinned.excerpt}</p>
                    </div>
                )}
                {meta.closingNote && <p className="alert-info break-words">{meta.closingNote}</p>}
                {meta.openRoot !== null && <p className="muted">{t('comments.one_open')}</p>}
                {meta.closed !== null ? (
                    <>
                        <p className="muted label-icon">
                            <AppIcon name="lock" />
                            {t(`comments.closed_${meta.closed}`)}
                        </p>
                        {/* What the reader can do about it, where they were about to write. */}
                        {meta.closed === 'unconfirmed' && (
                            <Link href="/email/verify" className="link">
                                <AppIcon name="mail-check" />
                                {t('nav.confirm_email')}
                            </Link>
                        )}
                        {meta.closed === 'questionnaire' && (
                            <Link href="/onboarding" className="link">
                                <AppIcon name="list-check" />
                                {t('nav.onboarding')}
                            </Link>
                        )}
                    </>
                ) : (
                    target?.parent !== 0 && (
                        <div>
                            <Button type="button" icon="reply" onClick={() => open(0)}>
                                {t(drafts.includes(0) ? 'comments.continue' : 'comments.write')}
                            </Button>
                        </div>
                    )
                )}
            </header>
            {target?.parent === 0 && meta.closed === null && (
                <Composer
                    post={post}
                    parent={null}
                    meta={meta}
                    picked={picked}
                    onPick={pickedUp}
                    onDone={(written) => {
                        collapse(0, false);
                        reload(written ? { written: String(written) } : {});
                    }}
                    onCollapse={(kept) => collapse(0, kept)}
                    onShowNew={() => reload()}
                    autoFocus
                />
            )}
            {branches.length === 0 && !meta.missing && <p className="card-body muted">{t('comments.none')}</p>}
            {waiting && (
                <div className="card-body">
                    <Skeleton shape="thread" />
                </div>
            )}
            <div className="stack" hidden={waiting} aria-busy={asking || undefined}>
                <InfiniteScroll
                    data="roots"
                    manual
                    preserveUrl
                    params={{
                        onStart: () => setRefused(false),
                        onHttpException: () => setRefused(true),
                        onNetworkError: () => setRefused(true),
                    }}
                    next={({ fetch, hasMore, loading }) =>
                        hasMore && (
                            <div className="form-stack">
                                {broken && !loading && (
                                    <p role="alert" className="field-error">
                                        <AppIcon name="error" />
                                        <span>{t('comments.load_failed')}</span>
                                    </p>
                                )}
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon={broken ? 'refresh' : 'expand'}
                                    busy={loading}
                                    className="w-full"
                                    onClick={fetch}
                                >
                                    {t(broken ? 'state.retry' : 'comments.more_branches')}
                                </Button>
                                {loading && <Skeleton shape="thread" />}
                            </div>
                        )
                    }
                >
                    <ul className="stack">{list.map(branch)}</ul>
                </InfiniteScroll>
            </div>
            <NoteDialog
                noting={noting}
                onClose={() => setNoting(null)}
                onSaved={() => {
                    setNoting(null);
                    reload();
                }}
            />
            <LinkDialog
                from={linking}
                branches={branches}
                onClose={() => setLinking(null)}
                onPick={(to) => {
                    curate('post', '/comment-links', { from: linking!, to });
                    setLinking(null);
                }}
            />
            {meta.settings && (
                <ThreadSettings
                    post={post}
                    settings={meta.settings}
                    open={configuring}
                    onClose={() => setConfiguring(false)}
                    onSaved={() => {
                        setConfiguring(false);
                        reload();
                    }}
                />
            )}
            <ConfirmDialog
                open={doomed !== null}
                title={t('comments.delete_title')}
                text={t('comments.delete_text')}
                confirmLabel={t('comments.delete')}
                icon="delete"
                busy={deleting}
                onClose={() => setDoomed(null)}
                onConfirm={() => {
                    setDeleting(true);
                    router.delete(`/comments/${doomed}`, {
                        preserveScroll: true,
                        preserveState: true,
                        only: ['thread'],
                        onSuccess: () => {
                            setDoomed(null);
                            reload();
                        },
                        onError: () => toast('comments.state_failed', 'error'),
                        onFinish: () => setDeleting(false),
                    });
                }}
            />
        </div>
    );
}
