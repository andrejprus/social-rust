import { useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { Switch } from '../Choice';
import { SignMark } from './ReactionGlyph';

export interface PreviewSign {
    label: string;
    image: string;
}

/** As many signs as a set may hold, by repeating those it has. */
export function padded<T>(signs: T[], length: number): T[] {
    return signs.length === 0 ? [] : Array.from({ length }, (_, at) => signs[at % signs.length]!);
}

/**
 * A set as readers will meet it: the picker row, on either theme, at phone width and filled
 * to the most it can hold, the names in the order the keyboard meets them, and a card.
 * `signs` come in the order offered, the quick bar first.
 */
export function ReactionSetPreview({ signs, most }: { signs: PreviewSign[]; most: number }) {
    const t = useT();
    const [dark, setDark] = useState(false);
    const [narrow, setNarrow] = useState(false);
    const [full, setFull] = useState(false);
    const row = full ? padded(signs, most) : signs;
    const first = signs[0];

    return (
        <section className="card-body form-stack" aria-labelledby="set-preview">
            <h2 id="set-preview" className="title-card label-icon">
                <AppIcon name="reveal" />
                {t('reaction_sets.preview')}
            </h2>
            <div className="flex flex-wrap gap-4">
                <Switch
                    label={t('reaction_sets.preview_dark')}
                    icon="moon"
                    checked={dark}
                    onChange={(event) => setDark(event.target.checked)}
                />
                <Switch
                    label={t('reaction_sets.preview_narrow')}
                    icon="narrower"
                    checked={narrow}
                    onChange={(event) => setNarrow(event.target.checked)}
                />
                <Switch
                    label={t('reaction_sets.preview_full')}
                    icon="wider"
                    checked={full}
                    onChange={(event) => setFull(event.target.checked)}
                />
            </div>
            <div
                className={`preview-frame ${dark ? 'theme-dark' : 'theme-light'} ${narrow ? 'preview-narrow' : ''}`}
                data-testid="preview-frame"
            >
                <div className="reaction-picker" role="group" aria-label={t('reaction_sets.preview_row')}>
                    {row.map((sign, index) => (
                        <span key={index} className="reaction">
                            <SignMark label={sign.label} image={sign.image} named />
                            {sign.label}
                        </span>
                    ))}
                </div>
                {first && (
                    <div className="preview-card">
                        <p className="font-semibold">{t('reaction_sets.sample_author')}</p>
                        <p>{t('reaction_sets.sample_text')}</p>
                        <div className="reactions-row">
                            <span className="reaction" aria-label={first.label}>
                                <SignMark label={first.label} image={first.image} named={false} />
                                12
                            </span>
                        </div>
                    </div>
                )}
            </div>
            <div>
                <h3 className="font-semibold">{t('reaction_sets.focus_order')}</h3>
                <ol className="preview-names">
                    {signs.map((sign, index) => (
                        <li key={index}>{sign.label}</li>
                    ))}
                </ol>
            </div>
        </section>
    );
}
