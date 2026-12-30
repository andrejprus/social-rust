import { router, usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { useT } from '../../lib/i18n';
import { AppIcon } from '../AppIcon';
import { reactionKeys, type ReactionKey, type Sign, type SignCatalogue } from './types';

const builtIn = (token: string): token is ReactionKey => (reactionKeys as readonly string[]).includes(token);

/** Tokens a reload was already asked for: a sign nobody can draw is not asked for again. */
const asked = new Set<string>();

/**
 * How a sign is called and drawn. A built-in one has its icon; one of a made set is in the
 * shared catalogue, which is fetched again when an answer names a sign newer than it.
 */
export function useSigns() {
    const t = useT();
    const catalogue = (usePage().props as { reactionSigns?: SignCatalogue }).reactionSigns;
    const sign = (token: string): Sign | null => (builtIn(token) ? null : (catalogue?.[token] ?? null));

    return {
        sign,
        name: (token: string) =>
            builtIn(token) ? t(`reactions.${token}`) : (sign(token)?.label ?? t('reactions.sign_unknown')),
        catalogue,
    };
}

/**
 * The picture of a sign, decorative: its name stands beside it or in the label of the
 * control. A picture that cannot be had is replaced by the name, unless it already shows.
 */
export function SignMark({ label, image, named }: { label: string; image: string; named: boolean }) {
    const picture = useRef<HTMLImageElement>(null);
    const [missing, setMissing] = useState(!image);

    useEffect(() => {
        const shown = picture.current;
        // A page from the server may have failed to load its pictures before it listened.
        setMissing(!image || Boolean(shown?.complete && shown.naturalWidth === 0));
    }, [image]);

    if (missing) return named ? null : <span className="reaction-word">{label}</span>;

    return (
        <img
            ref={picture}
            src={image}
            alt=""
            width={20}
            height={20}
            className="reaction-badge"
            onError={() => setMissing(true)}
        />
    );
}

/** `named` where the name of the sign is written next to it. */
export function ReactionGlyph({ token, named = false }: { token: string; named?: boolean }) {
    const { sign, name, catalogue } = useSigns();
    const found = sign(token);
    const unknown = !builtIn(token) && !found && Boolean(catalogue);

    useEffect(() => {
        if (!unknown || asked.has(token)) return;
        asked.add(token);
        router.reload({ only: ['reactionSigns'] });
    }, [unknown, token]);

    if (builtIn(token)) return <AppIcon name={token} />;
    if (found) return <SignMark label={found.label} image={found.image} named={named} />;

    return named ? <AppIcon name="react" /> : <span className="reaction-word">{name(token)}</span>;
}
