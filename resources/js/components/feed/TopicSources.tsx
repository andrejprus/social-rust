import { router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { useAction } from '../../lib/action';
import { useT, type Key } from '../../lib/i18n';
import { toast } from '../../lib/toast';
import { AppIcon } from '../AppIcon';
import { Button, ErrorText } from '../ui';
import { lookAt } from './FollowByAddress';
import { MuteList } from './Mutes';
import type { MuteTarget, TopicSource } from './sources';

/** The public topics: each one followed, looked into or kept out. */
export function TopicSources({ topics, onMute }: { topics: TopicSource[]; onMute: (target: MuteTarget) => void }) {
    const t = useT();
    const action = useAction<string>();
    const { errors } = usePage().props;
    const [looking, setLooking] = useState<string | null>(null);

    // The button answers at once; a refusal brings the old state back.
    const toggle = (topic: TopicSource) => {
        const flipped = router.optimistic<{ topics: TopicSource[] }>((props) => ({
            topics: props.topics.map((one) => (one.key === topic.key ? { ...one, followed: !one.followed } : one)),
        }));
        const options = action.track(topic.key, {
            preserveScroll: true,
            preserveState: true,
            onError: () => toast('follow.failed', 'error'),
        });
        if (topic.followed) flipped.delete('/feed/sources', { ...options, data: { topics: [topic.key] } });
        else flipped.post('/feed/sources', { kind: 'topic', key: topic.key, via: 'manual' }, options);
    };

    return (
        <section className="card-body form-stack" aria-labelledby="topics">
            <h2 id="topics" className="title-card label-icon">
                <AppIcon name="list" />
                {t('feed.topics')}
            </h2>
            <ErrorText>{errors.key}</ErrorText>
            <ul className="rows">
                {topics.map((topic) => {
                    const name = t(`interest.${topic.key}` as Key);

                    return (
                        <li key={topic.key} className="row flex-wrap">
                            <div className="min-w-0 flex-1 basis-40">
                                <p className="font-semibold break-words">{name}</p>
                                <MuteList mutes={topic.mutes} name={name} />
                            </div>
                            <div className="flex flex-wrap gap-2">
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon={topic.followed ? 'done' : 'rss'}
                                    busy={action.running === topic.key}
                                    aria-pressed={topic.followed}
                                    aria-label={t('follow.follow_label', { name })}
                                    onClick={() => toggle(topic)}
                                >
                                    {t(topic.followed ? 'feed.following' : 'follow.follow')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="reveal"
                                    busy={looking === topic.key}
                                    aria-label={t('feed.preview_label', { name })}
                                    onClick={() =>
                                        lookAt(
                                            { preview_kind: 'topic', preview_key: topic.key },
                                            {
                                                preserveScroll: false,
                                                onStart: () => setLooking(topic.key),
                                                onFinish: () => setLooking(null),
                                            },
                                        )
                                    }
                                >
                                    {t('feed.preview')}
                                </Button>
                                <Button
                                    type="button"
                                    variant="secondary"
                                    icon="hide"
                                    aria-label={t('feed.hide_source', { name })}
                                    onClick={() => onMute({ kind: 'topic', key: topic.key, name })}
                                >
                                    {t('feed.hide')}
                                </Button>
                            </div>
                        </li>
                    );
                })}
            </ul>
        </section>
    );
}
