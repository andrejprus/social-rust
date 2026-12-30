/** What the screens of one's own sets share: the covers, the shapes and the keys. */
import { router } from '@inertiajs/react';
import { useEffect } from 'react';

import type { Key, useT } from '../../lib/i18n';
import { AppIcon, type IconName } from '../AppIcon';
import type { Option } from '../Select';

/** The owner's own picture of a set. */
export interface CoverPicture {
    url: string;
    alt: string;
}

export type Cover = 'general' | 'nature' | 'technology' | 'food' | 'sport' | 'travel' | 'art' | 'music';

export const covers: Record<Cover, { icon: IconName; color: string }> = {
    general: { icon: 'list', color: 'circle-blue' },
    nature: { icon: 'leaf', color: 'circle-green' },
    technology: { icon: 'devices', color: 'circle-blue' },
    food: { icon: 'food', color: 'circle-amber' },
    sport: { icon: 'goals', color: 'circle-red' },
    travel: { icon: 'trips', color: 'circle-teal' },
    art: { icon: 'photo', color: 'circle-violet' },
    music: { icon: 'music', color: 'circle-violet' },
};

export const coverOptions = (names: Cover[], t: ReturnType<typeof useT>): Option[] =>
    names.map((name) => ({ value: name, label: t(`feedsets.cover_${name}`), icon: covers[name].icon }));

/** The sign of a set: its own picture, or else the built-in one in its colour. */
export function SetCover({ cover, picture }: { cover: Cover; picture?: CoverPicture | null }) {
    if (picture) return <img src={picture.url} alt={picture.alt} className="set-cover" />;

    return (
        <span className={covers[cover].color}>
            <AppIcon name={covers[cover].icon} size="lg" />
        </span>
    );
}

export interface SetTab {
    id: number;
    name: string;
    cover: Cover;
    picture?: CoverPicture | null;
    hotkey: number | null;
    onHome: boolean;
}

/** The set being read on the home screen. */
export interface OpenSet {
    id: number;
    name: string;
    description: string;
    cover: Cover;
    picture?: CoverPicture | null;
    updates: boolean;
}

export interface SetCard {
    id: number;
    name: string;
    description: string;
    cover: Cover;
    picture?: CoverPicture | null;
    hotkey: number | null;
    onHome: boolean;
    startsHome: boolean;
    hiddenUntil: string | null;
    hidden: boolean;
    copied: boolean;
    sources: number;
}

/** A source or a condition of a set. */
export interface Named {
    id: number;
    /** The kind of a source, the field of a condition. */
    kind: string;
    value: string;
    name: string | null;
    group: number;
    private: boolean;
    inherited: boolean;
}

export const sourceIcons: Record<string, IconName> = { author: 'user', topic: 'list', set: 'columns' };

export const fieldIcons: Record<string, IconName> = {
    topic: 'list',
    author: 'user',
    language: 'about',
    format: 'photo',
    link: 'link',
};

/** What a source or the value of a condition is called. */
export function valueName(item: Pick<Named, 'kind' | 'value' | 'name'>, t: ReturnType<typeof useT>): string {
    if (item.name) return item.name;
    if (item.kind === 'topic') return t(`interest.${item.value}` as Key);
    if (item.kind === 'language') return t(`language.${item.value}` as Key);
    if (item.kind === 'format') return t(`posts.format_${item.value}` as Key);
    if (item.kind === 'link') return t(item.value === 'yes' ? 'feedsets.link_yes' : 'feedsets.link_no');

    return t('feedsets.unavailable');
}

/** Whether a key pressed here is meant for something being written or chosen. */
const busyElsewhere = (target: EventTarget | null) =>
    (target instanceof HTMLElement &&
        (target.isContentEditable ||
            target.closest('input, textarea, select, [role="combobox"], [role="listbox"]') !== null)) ||
    document.querySelector('dialog[open]') !== null;

/** A digit opens its set, unless the reader turned single-key shortcuts off. */
export function useSetHotkeys(sets: SetTab[], enabled: boolean) {
    useEffect(() => {
        if (!enabled) return;
        const press = (event: KeyboardEvent) => {
            if (event.ctrlKey || event.metaKey || event.altKey || event.repeat || busyElsewhere(event.target)) return;
            const set = sets.find((one) => String(one.hotkey) === event.key);
            if (!set) return;
            event.preventDefault();
            router.get(`/feed?set=${set.id}`);
        };
        window.addEventListener('keydown', press);

        return () => window.removeEventListener('keydown', press);
    }, [sets, enabled]);
}
