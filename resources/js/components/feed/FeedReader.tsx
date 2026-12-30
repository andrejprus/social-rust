import { useEffect, useRef, useState } from 'react';

import { useT } from '../../lib/i18n';
import { sendJson } from '../../lib/send';
import { toast } from '../../lib/toast';
import { RadioGroup } from '../Choice';
import { useReading } from '../../lib/reading';
import { useViewed } from '../../lib/viewed';
import { Dialog } from '../Dialog';
import { PostArticle } from '../posts/PostArticle';
import type { PostView } from '../posts/types';
import { Button } from '../ui';
import type { FeedDisplay } from './display';

type Width = FeedDisplay['readerWidth'];

/** How much of the window one step down covers, so that a line is carried over. */
const STEP = 0.85;

/** Which screen of a scrolling box is on view, and of how many. */
export function screens(top: number, height: number, full: number): [number, number] {
    const step = Math.max(1, height * STEP);
    const total = 1 + Math.ceil(Math.max(0, full - height) / step);

    return [top + height >= full - 1 ? total : Math.min(total, 1 + Math.round(top / step)), total];
}

function Page({ post, width, onWidth }: { post: PostView; width: Width; onWidth: (width: Width) => void }) {
    const t = useT();
    const root = useRef<HTMLDivElement>(null);
    const text = useViewed<HTMLDivElement>(post.id, 'reader', 'open');
    useReading(text, post.id, 'reader');
    const [[screen, total], setScreen] = useState<[number, number]>([1, 1]);
    const box = () => root.current!.closest('dialog')!;
    const turn = (by: 1 | -1) => box().scrollBy({ top: by * box().clientHeight * STEP });

    useEffect(() => {
        const element = root.current!.closest('dialog')!;
        const count = () => setScreen(screens(element.scrollTop, element.clientHeight, element.scrollHeight));
        const keys = (event: KeyboardEvent) => {
            if (event.key !== 'PageDown' && event.key !== 'PageUp') return;
            event.preventDefault();
            turn(event.key === 'PageDown' ? 1 : -1);
        };
        count();
        element.addEventListener('scroll', count, { passive: true });
        element.addEventListener('keydown', keys);
        // The paragraph in the upper middle of the window is the one being read.
        const observer =
            typeof IntersectionObserver === 'undefined'
                ? null
                : new IntersectionObserver(
                      (entries) => {
                          for (const entry of entries) {
                              entry.target.classList.toggle('is-current', entry.isIntersecting);
                          }
                      },
                      { root: element, rootMargin: '-30% 0px -50% 0px' },
                  );
        for (const block of root.current!.querySelectorAll('.post-body > *')) observer?.observe(block);

        return () => {
            element.removeEventListener('scroll', count);
            element.removeEventListener('keydown', keys);
            observer?.disconnect();
        };
    }, [post, width]);

    return (
        <div ref={root} className="form-stack">
            <RadioGroup
                label={t('feed.reader_width')}
                name="reader_width"
                value={width}
                options={[
                    { value: 'narrow', label: t('feed.width_narrow'), icon: 'narrower' },
                    { value: 'usual', label: t('feed.width_usual'), icon: 'list' },
                    { value: 'wide', label: t('feed.width_wide'), icon: 'wider' },
                ]}
                onChange={(next) => onWidth(next as Width)}
            />
            <div ref={text} className={`feed-reader-text feed-reader-${width}`}>
                <PostArticle post={post} level={3} voting={false} />
            </div>
            <div className="feed-reader-turn">
                <Button
                    type="button"
                    variant="secondary"
                    icon="move-up"
                    disabled={screen <= 1}
                    onClick={() => turn(-1)}
                >
                    {t('feed.screen_back')}
                </Button>
                <p className="muted" role="status">
                    {t('feed.screen_of', { screen, total })}
                </p>
                <Button
                    type="button"
                    variant="secondary"
                    icon="move-down"
                    disabled={screen >= total}
                    onClick={() => turn(1)}
                >
                    {t('feed.screen_next')}
                </Button>
            </div>
        </div>
    );
}

/** One post with nothing beside it, at the line width the reader likes. */
export function FeedReader({
    post,
    width,
    onClose,
}: {
    /** The post being read; none keeps the window shut. */
    post: PostView | null;
    width: Width;
    onClose: () => void;
}) {
    const t = useT();
    const [chosen, setChosen] = useState(width);
    const choose = (next: Width) => {
        setChosen(next);
        sendJson('PUT', '/settings/feed/view/reader', { width: next })
            .then(({ status }) => {
                if (status !== 200) throw new Error(String(status));
            })
            .catch(() => toast('feed.width_failed', 'error'));
    };

    return (
        <Dialog open={post !== null} title={t('feed.reader')} onClose={onClose} className="dialog-reader">
            {post && <Page post={post} width={chosen} onWidth={choose} />}
        </Dialog>
    );
}
