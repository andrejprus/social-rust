import { useRemember } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { today } from '../../lib/date';
import { useT } from '../../lib/i18n';
import { DatePicker } from '../DatePicker';
import { Dialog } from '../Dialog';
import { Form } from '../Form';
import { IconButton } from '../IconButton';
import { Button } from '../ui';
import { dayIn, weekStart } from './days';
import { goTo, topCard } from './scroll';

/** Where the reader was before a jump. */
export interface Place {
    post: string;
}

/** The days of the feed: going to one, or to the start of its week. */
export function GoToDay({ zone, busy, onDay }: { zone: string; busy: boolean; onDay: (day: string) => void }) {
    const t = useT();
    const [open, setOpen] = useState(false);
    const [day, setDay] = useRemember('', 'feed-day');
    const go = (chosen: string) => {
        setOpen(false);
        onDay(chosen);
    };
    // The week of the chosen day, else of the card being read.
    const week = () => {
        const reading = topCard(document.body)?.querySelector('time')?.dateTime;

        return weekStart(day || (reading ? dayIn(reading, zone) : today()));
    };

    return (
        <>
            <Button type="button" variant="secondary" icon="calendar" busy={busy} onClick={() => setOpen(true)}>
                {t('feed.go_to_day')}
            </Button>
            <Dialog open={open} title={t('feed.go_to_day')} icon="calendar" onClose={() => setOpen(false)}>
                <Form title={t('feed.day_form')} level={3} method="get" onSubmit={() => day && go(day)}>
                    <DatePicker label={t('feed.day')} icon="calendar" name="date" value={day} onChange={setDay} />
                    <div className="flex flex-wrap justify-end gap-2">
                        <Button type="button" variant="secondary" icon="history" busy={busy} onClick={() => go(week())}>
                            {t('feed.week_start')}
                        </Button>
                        <Button icon="check" busy={busy}>
                            {t('feed.show_day')}
                        </Button>
                    </div>
                </Form>
            </Dialog>
        </>
    );
}

/** Back to the top in one press, and from there back to where the reader was. */
export function ToTop() {
    const t = useT();
    const [down, setDown] = useState(false);
    const [from, setFrom] = useState<HTMLElement | null>(null);

    useEffect(() => {
        const onScroll = () => setDown(window.scrollY > 600);
        window.addEventListener('scroll', onScroll, { passive: true });

        return () => window.removeEventListener('scroll', onScroll);
    }, []);

    const top = () => {
        setFrom(topCard(document.body) ?? null);
        window.scrollTo({ top: 0 });
        const heading = document.querySelector<HTMLElement>('main h1');
        if (heading) {
            heading.tabIndex = -1;
            heading.focus({ preventScroll: true });
        }
    };

    return (
        <div className="feed-jump">
            {down ? (
                <IconButton icon="move-up" label={t('feed.to_top')} align="end" side="top" onClick={top} />
            ) : (
                from?.isConnected && (
                    <IconButton
                        icon="undo"
                        label={t('feed.return')}
                        align="end"
                        side="top"
                        onClick={() => {
                            goTo(from);
                            setFrom(null);
                        }}
                    />
                )
            )}
        </div>
    );
}
