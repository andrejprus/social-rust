/**
 * Which layout each page sits in. Inertia keeps a layout on screen between two pages that
 * name it, so the header, the side lists and their counters are built once. A frame says
 * what the layout shows of the page, worked out from the page's props on both sides.
 */
import type { SharedPageProps } from '@inertiajs/core';

import { translator, type Translate } from '../lib/i18n';
import AppLayout, { type AppFrame } from './AppLayout';
import FriendsLayout from './FriendsLayout';
import GuestLayout, { type GuestFrame } from './GuestLayout';
import PostsLayout from './PostsLayout';
import SettingsLayout from './SettingsLayout';

type Read<P, R> = (props: P & SharedPageProps, t: Translate) => R;

const read = <P, R>(frame: Read<P, R>, props: SharedPageProps) =>
    frame(props as P & SharedPageProps, translator(props.translations, props.locale));

/** A page of the signed-in application. */
export const inApp =
    <P = unknown>(frame: Read<P, AppFrame>) =>
    (props: SharedPageProps) => [AppLayout, read(frame, props)];

/** A page of somebody without an account, or one that asks for a single thing. */
export const inGuest =
    <P = unknown>(frame: Read<P, GuestFrame>) =>
    (props: SharedPageProps) => [GuestLayout, read(frame, props)];

/** A page anybody may read: a signed-in reader keeps the header they came with. */
export const forAnyone =
    <P = unknown>(frame: Read<P, AppFrame>) =>
    (props: SharedPageProps) => {
        const shown = read(frame, props);

        return props.user ? [AppLayout, shown] : [GuestLayout, { title: shown.title, variant: 'document' }];
    };

export const inSettings =
    <P = unknown>(title: Read<P, string>) =>
    (props: SharedPageProps) => [[AppLayout, { title: read(title, props), sidebars: false }], SettingsLayout];

export const inFriends =
    <P = unknown>(title: Read<P, string>) =>
    (props: SharedPageProps) => {
        const shown = read(title, props);

        return [
            [AppLayout, { title: shown, sidebars: false }],
            [FriendsLayout, { title: shown }],
        ];
    };

/** One's own posts. `createFrom` offers a new post, returning to that address. */
export const inPosts =
    <P = unknown>(title: Read<P, string>, createFrom?: string) =>
    (props: SharedPageProps) => {
        const shown = read(title, props);

        return [
            [AppLayout, { title: shown }],
            [PostsLayout, { title: shown, createFrom }],
        ];
    };
