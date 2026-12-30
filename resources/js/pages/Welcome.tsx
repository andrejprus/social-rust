import { Deferred, Link, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { AppIcon, type IconName } from '../components/AppIcon';
import { Switch } from '../components/Choice';
import { Suggested } from '../components/feed/FeedWelcome';
import type { Suggestion } from '../components/feed/types';
import { FilterPanel, type FilterField, type FilterValues } from '../components/FilterPanel';
import { Form } from '../components/Form';
import { Skeleton, Spinner } from '../components/Loading';
import { PinButton } from '../components/PinButton';
import { Select } from '../components/Select';
import { ErrorState } from '../components/States';
import { Avatar, Button, buttonClass, EmptyState } from '../components/ui';
import { inApp } from '../layouts/frames';
import { useAction } from '../lib/action';
import { useT, type Key } from '../lib/i18n';
import type { NavItem } from '../types';

type StepKey =
    | 'hello'
    | 'follow'
    | 'friendship'
    | 'privacy'
    | 'audiences'
    | 'post'
    | 'people'
    | 'profile'
    | 'sections'
    | 'support';

interface Task {
    key: string;
    action: 'follow' | 'write' | 'settings';
    path: string;
    done: boolean;
}

const stepIcons: Record<StepKey, IconName> = {
    hello: 'home',
    follow: 'rss',
    friendship: 'friends',
    privacy: 'privacy',
    audiences: 'lock',
    post: 'create',
    people: 'user-search',
    profile: 'user',
    sections: 'pin',
    support: 'help',
};

const actionIcons: Record<Task['action'], IconName> = { follow: 'rss', write: 'create', settings: 'settings' };

const audiences: [string, IconName][] = [
    ['everyone', 'everyone'],
    ['members', 'groups'],
    ['friends', 'friends'],
    ['close', 'star'],
    ['custom', 'circles'],
    ['only_me', 'lock'],
];

interface Props {
    name: string;
    step: StepKey;
    steps: StepKey[];
    done: string[];
    running: boolean;
    completed: boolean;
    tasks: Task[];
    emptyFeed: boolean;
    returnTo: string;
    destinations: string[];
    homeTab: string;
    homeTabs: string[];
    postAudience: string;
    sections: NavItem[];
    suggestions?: Suggestion[];
}

export default function Welcome(props: Props) {
    const { running, completed, tasks } = props;
    const t = useT();
    const action = useAction<string>();

    return (
        <>
            <h1 className="title-page">{t('welcome.title')}</h1>
            {running ? (
                <Tour {...props} />
            ) : (
                <section className="card-body form-stack">
                    <p>{t(completed ? 'welcome.completed' : 'welcome.skipped')}</p>
                    <Button
                        type="button"
                        variant="secondary"
                        icon="refresh"
                        busy={action.running === 'replay'}
                        onClick={() => router.post('/welcome/replay', {}, action.track('replay'))}
                    >
                        {t('welcome.replay')}
                    </Button>
                </section>
            )}
            <Tasks tasks={tasks} />
        </>
    );
}

Welcome.layout = inApp((_: Props, t) => ({ title: t('welcome.title') }));

function Tour(props: Props) {
    const { step, steps, done, destinations, returnTo } = props;
    const t = useT();
    const action = useAction<string>();
    const at = steps.indexOf(step);
    const next = steps[at + 1];
    const previous = steps[at - 1];
    const [to, setTo] = useState(returnTo);
    const go = (name: string, target: StepKey, passed?: StepKey) =>
        router.post('/welcome/step', { step: target, passed }, action.track(name, { preserveScroll: true }));

    return (
        <section className="card-body form-stack" aria-labelledby="welcome-step">
            <ol className="steps" aria-label={t('welcome.step_of', { step: at + 1, total: steps.length })}>
                {steps.map((key) => (
                    <li
                        key={key}
                        data-done={done.includes(key) || undefined}
                        aria-current={key === step ? 'step' : undefined}
                    >
                        <span className="sr-only">
                            {t(`welcome.${key}_title` as Key, { name: props.name })}
                            {done.includes(key) && `, ${t('welcome.done')}`}
                        </span>
                    </li>
                ))}
            </ol>
            <p className="muted">{t('welcome.step_of', { step: at + 1, total: steps.length })}</p>
            <h2 id="welcome-step" className="title-card label-icon">
                <AppIcon name={stepIcons[step]} />
                {t(`welcome.${step}_title` as Key, { name: props.name })}
            </h2>
            <p>{t(`welcome.${step}_text` as Key)}</p>
            <Body {...props} />
            <div className="flex flex-wrap gap-2">
                {previous && (
                    <Button
                        type="button"
                        variant="secondary"
                        icon="back"
                        busy={action.running === 'back'}
                        onClick={() => go('back', previous)}
                    >
                        {t('welcome.back')}
                    </Button>
                )}
                {next && (
                    <Button
                        type="button"
                        icon="forward"
                        busy={action.running === 'next'}
                        onClick={() => go('next', next, step)}
                    >
                        {t('welcome.next')}
                    </Button>
                )}
                <Button
                    type="button"
                    variant="secondary"
                    icon="clear"
                    busy={action.running === 'skip'}
                    onClick={() => router.post('/welcome/skip', {}, action.track('skip'))}
                >
                    {t('welcome.skip')}
                </Button>
            </div>
            {!next && (
                <Form
                    title={t('welcome.finish_title')}
                    icon="check"
                    level={3}
                    onSubmit={() => router.post('/welcome/finish', { to }, action.track('finish'))}
                >
                    <Select
                        label={t('welcome.finish_to')}
                        name="to"
                        icon="forward"
                        value={to}
                        options={destinations.map((value) => ({
                            value,
                            label: t(`welcome.to_${value}` as Key),
                            icon: 'forward' as const,
                        }))}
                        onChange={setTo}
                    />
                    <Button icon="check" busy={action.running === 'finish'}>
                        {t('welcome.finish')}
                    </Button>
                </Form>
            )}
        </section>
    );
}

/** What one step offers beside its words. */
function Body(props: Props) {
    const t = useT();
    const { user } = usePage().props;

    switch (props.step) {
        case 'follow':
            return <Follows {...props} />;
        case 'friendship':
            return (
                <ul className="form-stack">
                    {(['follow', 'friend'] as const).map((kind) => (
                        <li key={kind} className="label-icon">
                            <AppIcon name={kind === 'follow' ? 'rss' : 'friends'} />
                            {t(`welcome.example_${kind}`)}
                        </li>
                    ))}
                </ul>
            );
        case 'privacy':
            return (
                <>
                    <p className="label-icon">
                        <AppIcon name="posts" />
                        {t('welcome.privacy_now', { audience: t(`post_audience.${props.postAudience}` as Key) })}
                    </p>
                    <Link href="/settings/privacy" className={buttonClass('secondary')}>
                        <AppIcon name="privacy" />
                        {t('welcome.privacy_open')}
                    </Link>
                </>
            );
        case 'audiences':
            return (
                <ul className="form-stack">
                    {audiences.map(([audience, icon]) => (
                        <li key={audience} className="label-icon">
                            <AppIcon name={icon} />
                            <span>
                                <strong>{t(`post_audience.${audience}` as Key)}</strong>
                                {': '}
                                {t(`welcome.audience_${audience}` as Key)}
                            </span>
                        </li>
                    ))}
                </ul>
            );
        case 'post':
            return (
                <Link href="/posts/create?audience=only_me" className={buttonClass('secondary')}>
                    <AppIcon name="create" />
                    {t('welcome.post_open')}
                </Link>
            );
        case 'people':
            return (
                <Link href="/people" className={buttonClass('secondary')}>
                    <AppIcon name="user-search" />
                    {t('welcome.people_open')}
                </Link>
            );
        case 'profile':
            return (
                user && (
                    <div className="row flex-wrap">
                        <Avatar user={user} />
                        <div className="min-w-0 flex-1">
                            <p className="font-semibold break-words">{user.name}</p>
                            <p className="muted break-all">@{user.handle}</p>
                        </div>
                        <Link href={`/u/${user.handle}`} className={buttonClass('secondary')}>
                            <AppIcon name="reveal" />
                            {t('welcome.profile_open')}
                        </Link>
                    </div>
                )
            );
        case 'sections':
            return <Sections {...props} />;
        case 'support':
            return (
                <div className="flex flex-wrap gap-2">
                    <Link href="/help" className={buttonClass('secondary')}>
                        <AppIcon name="help" />
                        {t('nav.help')}
                    </Link>
                    <Link href="/contact" className={buttonClass('secondary')}>
                        <AppIcon name="contact" />
                        {t('nav.contact')}
                    </Link>
                </div>
            );
        default:
            return null;
    }
}

function Follows({ suggestions, emptyFeed }: Props) {
    const t = useT();
    const action = useAction<'retry' | 'empty'>();
    const [source, setSource] = useState('all');
    const shown = (suggestions ?? []).filter((one) => source === 'all' || one.topics.length > 0);

    return (
        <>
            <Select
                label={t('welcome.source')}
                name="source"
                icon="filter"
                value={source}
                options={[
                    { value: 'all', label: t('welcome.source_all'), icon: 'everyone' as const },
                    { value: 'interests', label: t('welcome.source_interests'), icon: 'star' as const },
                ]}
                onChange={setSource}
            />
            <Deferred
                data="suggestions"
                fallback={<Skeleton shape="list" />}
                rescue={
                    <ErrorState
                        text={t('feed.welcome_failed')}
                        busy={action.running === 'retry'}
                        onRetry={() => router.reload(action.track('retry', { only: ['suggestions'] }))}
                    />
                }
            >
                <Suggested suggestions={shown} />
            </Deferred>
            <p className="muted">{t('welcome.undo_follow')}</p>
            <div className="flex flex-wrap gap-2">
                <Link href="/feed/sources" className={buttonClass('secondary')}>
                    <AppIcon name="rss" />
                    {t('feed.sources')}
                </Link>
                <Link href="/people" className={buttonClass('secondary')}>
                    <AppIcon name="user-search" />
                    {t('nav.people')}
                </Link>
                <Link href="/starter-sets" className={buttonClass('secondary')}>
                    <AppIcon name="star" />
                    {t('nav.starter_sets')}
                </Link>
            </div>
            <Switch
                label={t('welcome.empty_feed')}
                icon="feed"
                checked={emptyFeed}
                disabled={action.running === 'empty'}
                aria-busy={action.running === 'empty' || undefined}
                onChange={(event) =>
                    router.put(
                        '/welcome/empty-feed',
                        { empty: event.target.checked },
                        action.track('empty', { preserveScroll: true }),
                    )
                }
            />
            {action.running === 'empty' && <Spinner />}
        </>
    );
}

function Sections({ sections, homeTab, homeTabs }: Props) {
    const t = useT();
    const action = useAction<'tab'>();

    return (
        <>
            <ul className="rows">
                {sections.map((section) => (
                    <li key={section.key} className="row">
                        <Link href={section.path} className="link flex-1">
                            <AppIcon name={section.icon} />
                            {t(`nav.${section.key}` as Key)}
                        </Link>
                        <PinButton module={section.key} />
                    </li>
                ))}
            </ul>
            <Select
                label={t('welcome.home_tab')}
                name="tab"
                icon="home"
                value={homeTab}
                busy={action.running === 'tab'}
                options={homeTabs.map((value) => ({
                    value,
                    label: t(`feed.tab_${value}` as Key),
                    icon: 'feed' as const,
                }))}
                onChange={(tab) =>
                    router.put('/welcome/home-tab', { tab }, action.track('tab', { preserveScroll: true }))
                }
            />
        </>
    );
}

/** The first things to try, open ones first told apart from those done. */
function Tasks({ tasks }: { tasks: Task[] }) {
    const t = useT();
    const [filters, setFilters] = useState<FilterValues>({ readiness: '', action: '' });
    const matching = (values: FilterValues) =>
        tasks.filter(
            (task) =>
                (!values.readiness || (values.readiness === 'done') === task.done) &&
                (!values.action || task.action === values.action),
        );
    const fields: FilterField[] = [
        {
            name: 'readiness',
            label: t('welcome.readiness'),
            icon: 'success',
            options: [
                { value: 'open', label: t('welcome.open'), icon: 'pending' },
                { value: 'done', label: t('welcome.done'), icon: 'success' },
            ],
        },
        {
            name: 'action',
            label: t('welcome.action'),
            icon: 'list-check',
            options: (Object.keys(actionIcons) as Task['action'][]).map((value) => ({
                value,
                label: t(`welcome.action_${value}`),
                icon: actionIcons[value],
            })),
        },
    ];
    const shown = matching(filters);

    return (
        <section className="card-body form-stack" aria-labelledby="welcome-tasks">
            <h2 id="welcome-tasks" className="title-card label-icon">
                <AppIcon name="list-check" />
                {t('welcome.tasks_title', { done: tasks.filter((task) => task.done).length, total: tasks.length })}
            </h2>
            <FilterPanel
                fields={fields}
                value={filters}
                total={tasks.length}
                count={(values) => matching(values).length}
                onApply={setFilters}
            />
            {shown.length === 0 ? (
                <EmptyState icon="list-check" title={t('welcome.no_tasks')} text={t('welcome.no_tasks_text')} />
            ) : (
                <ul className="rows">
                    {shown.map((task) => (
                        <li key={task.key} className="row">
                            <AppIcon
                                name={task.done ? 'success' : 'pending'}
                                label={t(task.done ? 'welcome.done' : 'welcome.open')}
                            />
                            <Link href={task.path} className={`link flex-1 ${task.done ? 'task-done' : ''}`}>
                                <AppIcon name={actionIcons[task.action]} />
                                {t(`welcome.task_${task.key}` as Key)}
                            </Link>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
