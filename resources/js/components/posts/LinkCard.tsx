import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';

export interface CardView {
    url: string;
    domain: string;
    title: string | null;
    description: string | null;
    publisher: string | null;
    lang: string | null;
    ownTitle: boolean;
    ownDescription: boolean;
    iconUrl: string | null;
    coverUrl: string | null;
    coverAlt: string | null;
    variant: 'wide' | 'narrow';
    position: 'below' | 'above';
}

function languageName(code: string) {
    try {
        return new Intl.DisplayNames(['en'], { type: 'language' }).of(code) ?? code;
    } catch {
        return code;
    }
}

/** What a post shows about one of its addresses. The domain is said apart from any caption. */
export function LinkCard({ card }: { card: CardView }) {
    const t = useT();

    return (
        <aside className={`link-card link-card-${card.variant}`} aria-label={t('link_card.title')}>
            {card.coverUrl && <img src={card.coverUrl} alt={card.coverAlt ?? ''} className="link-card-cover" />}
            <div className="min-w-0">
                <p className="muted label-icon">
                    {card.iconUrl ? (
                        <img src={card.iconUrl} alt="" className="link-card-icon" />
                    ) : (
                        <AppIcon name="link" />
                    )}
                    <span className="break-all">{card.domain}</span>
                    {card.publisher && <span className="break-words">{card.publisher}</span>}
                    {card.lang && (
                        <span className="status status-quiet">
                            {t('link_card.language', { language: languageName(card.lang) })}
                        </span>
                    )}
                </p>
                <p className="font-semibold break-words" lang={card.ownTitle ? undefined : (card.lang ?? undefined)}>
                    <a href={card.url} className="link" target="_blank" rel="noopener noreferrer nofollow">
                        {card.title ?? card.url}
                    </a>
                </p>
                {card.description && (
                    <p className="muted break-words" lang={card.ownDescription ? undefined : (card.lang ?? undefined)}>
                        {card.description}
                    </p>
                )}
            </div>
        </aside>
    );
}
