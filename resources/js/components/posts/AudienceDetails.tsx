import { useState } from 'react';

import { useT } from '../../lib/i18n';
import type { CircleSummary, PersonSummary } from '../../types';
import { Checkbox, Switch } from '../Choice';
import { Form } from '../Form';
import { PickList } from '../PickList';
import { Select } from '../Select';
import { Tabs } from '../Tabs';
import { Button } from '../ui';
import { LivePreview } from './AudiencePreview';
import { postAudienceIcons, postAudiences, type Choice, type PostAudience, type PostView } from './types';

type Tab = 'readers' | 'except' | 'sharing' | 'preview';

export function AudienceChoice({
    label,
    name,
    value,
    onChange,
    error,
}: {
    label: string;
    name: string;
    value: PostAudience;
    onChange: (value: PostAudience) => void;
    error?: string;
}) {
    const t = useT();

    return (
        <Select
            label={label}
            name={name}
            icon={postAudienceIcons[value]}
            value={value}
            error={error}
            options={postAudiences.map((audience) => ({
                value: audience,
                label: t(`post_audience.${audience}`),
                icon: postAudienceIcons[audience],
            }))}
            onChange={(next) => onChange(next as PostAudience)}
        />
    );
}

function CirclePicks({
    label,
    circles,
    selected,
    onChange,
}: {
    label: string;
    circles: CircleSummary[];
    selected: number[];
    onChange: (selected: number[]) => void;
}) {
    if (circles.length === 0) return null;

    return (
        <fieldset>
            <legend className="label">{label}</legend>
            <ul className="rows pick-list">
                {circles.map((circle) => (
                    <li key={circle.id}>
                        <Checkbox
                            label={circle.name}
                            icon="circles"
                            checked={selected.includes(circle.id)}
                            onChange={(event) =>
                                onChange(
                                    event.target.checked
                                        ? [...selected, circle.id]
                                        : selected.filter((id) => id !== circle.id),
                                )
                            }
                        />
                    </li>
                ))}
            </ul>
        </fieldset>
    );
}

/**
 * Everything about who reads besides the main choice: the named readers, the exceptions in a
 * tab of their own, how the post may travel and a preview.
 */
export function AudienceDetails({
    choice,
    onChange,
    keepMembers,
    onKeepMembers,
    circles,
    friends,
    media,
    onFingerprint,
    onDone,
    submitLabel,
    busy = false,
    post,
    shownPost,
}: {
    post?: string;
    shownPost: PostView;
    choice: Choice;
    onChange: (choice: Choice) => void;
    keepMembers: boolean;
    onKeepMembers: (keep: boolean) => void;
    circles: CircleSummary[];
    friends: PersonSummary[];
    media: number[];
    onFingerprint: (fingerprint: string) => void;
    onDone: () => void;
    submitLabel?: string;
    busy?: boolean;
}) {
    const t = useT();
    const [tab, setTab] = useState<Tab>('readers');
    const set = (change: Partial<Choice>) => onChange({ ...choice, ...change });
    const everyone = choice.audience === 'everyone';

    return (
        <Form title={t('posts.audience_details')} level={3} onSubmit={onDone}>
            <Tabs
                label={t('posts.audience_details')}
                value={tab}
                onChange={setTab}
                tabs={[
                    { id: 'readers', label: t('posts.tab_readers'), icon: 'friends' },
                    { id: 'except', label: t('posts.tab_except'), icon: 'forbidden' },
                    { id: 'sharing', label: t('posts.tab_sharing'), icon: 'send' },
                    { id: 'preview', label: t('posts.tab_preview'), icon: 'reveal' },
                ]}
            >
                <div className="form-stack pt-3">
                    {tab === 'readers' && (
                        <>
                            <AudienceChoice
                                label={t('posts.who_reads')}
                                name="audience"
                                value={choice.audience}
                                onChange={(audience) => set({ audience })}
                            />
                            {choice.audience === 'custom' && (
                                <>
                                    <CirclePicks
                                        label={t('posts.from_circles')}
                                        circles={circles}
                                        selected={choice.includeCircles}
                                        onChange={(includeCircles) => set({ includeCircles })}
                                    />
                                    {choice.includeCircles.length > 0 && (
                                        <Switch
                                            label={t('posts.keep_members')}
                                            checked={keepMembers}
                                            onChange={(event) => onKeepMembers(event.target.checked)}
                                        />
                                    )}
                                    {friends.length > 0 ? (
                                        <PickList
                                            label={t('posts.from_friends')}
                                            people={friends}
                                            selected={choice.includePeople}
                                            onChange={(includePeople) => set({ includePeople })}
                                        />
                                    ) : (
                                        <p className="muted">{t('posts.no_friends')}</p>
                                    )}
                                </>
                            )}
                            <AudienceChoice
                                label={t('posts.who_comments')}
                                name="comment"
                                value={choice.comment}
                                onChange={(comment) => set({ comment })}
                            />
                        </>
                    )}
                    {tab === 'except' && (
                        <>
                            <p className="muted">{t('posts.except_intro')}</p>
                            <CirclePicks
                                label={t('posts.except_circles')}
                                circles={circles}
                                selected={choice.excludeCircles}
                                onChange={(excludeCircles) => set({ excludeCircles })}
                            />
                            {friends.length > 0 ? (
                                <PickList
                                    label={t('posts.except_people')}
                                    people={friends}
                                    selected={choice.excludePeople}
                                    onChange={(excludePeople) => set({ excludePeople })}
                                />
                            ) : (
                                <p className="muted">{t('posts.no_friends')}</p>
                            )}
                        </>
                    )}
                    {tab === 'sharing' && (
                        <>
                            <Switch
                                label={t('posts.allow_reposts')}
                                checked={choice.allowReposts}
                                onChange={(event) => set({ allowReposts: event.target.checked })}
                            />
                            <Switch
                                label={t('posts.allow_embed')}
                                checked={choice.allowEmbed}
                                disabled={!everyone}
                                onChange={(event) => set({ allowEmbed: event.target.checked })}
                            />
                            <Switch
                                label={t('posts.indexable')}
                                checked={choice.indexable}
                                disabled={!everyone}
                                onChange={(event) => set({ indexable: event.target.checked })}
                            />
                            <Switch
                                label={t('posts.in_catalog')}
                                checked={choice.inCatalog}
                                disabled={!everyone}
                                onChange={(event) => set({ inCatalog: event.target.checked })}
                            />
                            {!everyone && <p className="muted">{t('posts.public_only')}</p>}
                        </>
                    )}
                    {tab === 'preview' && (
                        <LivePreview
                            choice={choice}
                            media={media}
                            friends={friends}
                            onFingerprint={onFingerprint}
                            post={post}
                            keepMembers={keepMembers}
                            shownPost={shownPost}
                        />
                    )}
                </div>
            </Tabs>
            <Button icon="check" className="w-full" busy={busy}>
                {submitLabel ?? t('posts.done')}
            </Button>
        </Form>
    );
}
