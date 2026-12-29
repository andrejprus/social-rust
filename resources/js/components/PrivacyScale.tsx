import { useT } from '../lib/i18n';
import type { Audience } from '../types';
import { AppIcon } from './AppIcon';
import { audienceIcons } from './AudienceSelect';

/** From the most closed choice to the most open one. */
export const privacyScale: Audience[] = ['only_me', 'friends', 'members', 'everyone'];

/**
 * What the audience signs mean. The number of filled steps repeats the order, so it can be
 * read without colour.
 */
export function PrivacyScale() {
    const t = useT();

    return (
        <div className="privacy-scale">
            <p className="label">{t('privacy.scale_title')}</p>
            <ol aria-label={t('privacy.scale_title')}>
                {privacyScale.map((audience, level) => (
                    <li key={audience}>
                        <AppIcon name={audienceIcons[audience]} />
                        <span className="min-w-0 flex-1">
                            <strong>{t(`audience.${audience}`)}</strong>
                            <span className="muted block">{t(`privacy.scale_${audience}`)}</span>
                        </span>
                        <span
                            role="img"
                            aria-label={t('privacy.scale_level', { level: level + 1, total: privacyScale.length })}
                        >
                            <span aria-hidden="true" className="scale-steps">
                                {privacyScale.map((step, index) => (
                                    <span key={step} data-filled={index <= level || undefined} />
                                ))}
                            </span>
                        </span>
                    </li>
                ))}
            </ol>
        </div>
    );
}
