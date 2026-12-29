import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { addMonths, today } from '../../lib/date';
import { useT, type Key } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Calendar } from '../Calendar';
import { When } from '../When';
import { muteTabLabel } from './Mutes';
import type { SourceReturn } from './sources';

/** The days hidden sources come back, on a calendar and as a list. */
export function Returns({ returns }: { returns: SourceReturn[] }) {
    const t = useT();
    const { locale } = usePage().props;
    const [day, setDay] = useState('');
    // The calendar knows today only in the browser.
    const [now, setNow] = useState('');
    const shown = day ? returns.filter((entry) => entry.date === day) : returns;

    useEffect(() => setNow(today()), [locale]);

    return (
        <section className="card-body form-stack" aria-labelledby="returns">
            <h2 id="returns" className="title-card label-icon">
                <AppIcon name="calendar" />
                {t('feed.returns')}
            </h2>
            {returns.length === 0 ? (
                <p className="muted">{t('feed.no_returns')}</p>
            ) : (
                <>
                    {now && (
                        <Calendar
                            value={day || (returns[0].date > now ? returns[0].date : now)}
                            min={now}
                            max={addMonths(now, 24)}
                            marked={returns.map((entry) => entry.date)}
                            focusOnOpen={false}
                            onSelect={(date) => setDay(date === day ? '' : date)}
                        />
                    )}
                    {day && shown.length === 0 && <p className="muted">{t('feed.nobody_that_day')}</p>}
                    <ul className="rows">
                        {shown.map((entry) => (
                            <li
                                key={`${entry.mute ?? 'follow'}-${entry.author ?? entry.topic}`}
                                className="row flex-wrap"
                            >
                                <AppIcon name={entry.topic ? 'list' : 'user'} />
                                <p className="min-w-0 flex-1 font-semibold break-words">
                                    {entry.topic ? t(`interest.${entry.topic}` as Key) : entry.name}
                                </p>
                                <p className="muted">
                                    <When text="feed.back_on" at={entry.date} day />
                                    {` (${t(muteTabLabel(entry.tab))})`}
                                </p>
                            </li>
                        ))}
                    </ul>
                </>
            )}
        </section>
    );
}
