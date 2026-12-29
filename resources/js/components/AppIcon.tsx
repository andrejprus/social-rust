import {
    IconAddressBook,
    IconAlarm,
    IconAlertTriangle,
    IconApps,
    IconArrowBackUp,
    IconArrowBigUp,
    IconArrowDown,
    IconArrowLeft,
    IconArrowRight,
    IconArrowUp,
    IconArrowsDiff,
    IconArrowsExchange,
    IconArrowsJoin,
    IconArticle,
    IconAt,
    IconBan,
    IconBell,
    IconBook,
    IconBookmark,
    IconBriefcase,
    IconBuildingStore,
    IconCake,
    IconCalendar,
    IconCalendarEvent,
    IconChartBar,
    IconCheck,
    IconChecklist,
    IconChevronDown,
    IconChevronUp,
    IconCircle,
    IconCircleCheck,
    IconCircleDashed,
    IconCircles,
    IconClock,
    IconCookie,
    IconCopy,
    IconDeviceFloppy,
    IconDeviceGamepad2,
    IconDeviceTv,
    IconDevices,
    IconEye,
    IconEyeOff,
    IconFileText,
    IconFilter,
    IconFlag,
    IconGavel,
    IconGenderBigender,
    IconGenderFemale,
    IconGenderGenderless,
    IconGenderMale,
    IconGift,
    IconHeart,
    IconHelpCircle,
    IconHistory,
    IconHome,
    IconHourglass,
    IconIcons,
    IconInbox,
    IconInfoCircle,
    IconKey,
    IconLayoutKanban,
    IconLayoutSidebarLeftCollapse,
    IconLayoutSidebarLeftExpand,
    IconLibraryPhoto,
    IconListCheck,
    IconLoader2,
    IconLock,
    IconLogin,
    IconLogout,
    IconMail,
    IconMailCheck,
    IconMailForward,
    IconMapPin,
    IconMessage,
    IconMessageReport,
    IconMessages,
    IconMoon,
    IconNews,
    IconNotebook,
    IconPencil,
    IconPhoto,
    IconPin,
    IconPinnedOff,
    IconPlane,
    IconPlayerPause,
    IconPlayerPlay,
    IconPlus,
    IconQrcode,
    IconQuestionMark,
    IconRefresh,
    IconRss,
    IconSchool,
    IconSearch,
    IconSend,
    IconSettings,
    IconShield,
    IconShieldLock,
    IconShoppingBag,
    IconStar,
    IconSun,
    IconTag,
    IconTarget,
    IconTool,
    IconTrash,
    IconUpload,
    IconUser,
    IconUserCircle,
    IconUserMinus,
    IconUserPlus,
    IconUserSquare,
    IconUsers,
    IconUsersGroup,
    IconViewportNarrow,
    IconViewportWide,
    IconWifi,
    IconWifiOff,
    IconWorld,
    IconX,
} from '@tabler/icons-react';

/** What the person does: buttons and menu entries that act. */
export const actionIcons = {
    create: IconPlus,
    edit: IconPencil,
    delete: IconTrash,
    search: IconSearch,
    clear: IconX,
    filter: IconFilter,
    copy: IconCopy,
    hide: IconEyeOff,
    reveal: IconEye,
    refresh: IconRefresh,
    save: IconDeviceFloppy,
    send: IconSend,
    upload: IconUpload,
    login: IconLogin,
    logout: IconLogout,
    check: IconCheck,
    unfriend: IconUserMinus,
    pause: IconPlayerPause,
    play: IconPlayerPlay,
    undo: IconArrowBackUp,
    move: IconArrowsExchange,
    merge: IconArrowsJoin,
    compare: IconArrowsDiff,
    pin: IconPin,
    unpin: IconPinnedOff,
    'move-up': IconArrowUp,
    'move-down': IconArrowDown,
    'collapse-menu': IconLayoutSidebarLeftCollapse,
    'expand-menu': IconLayoutSidebarLeftExpand,
    narrower: IconViewportNarrow,
    wider: IconViewportWide,
    moon: IconMoon,
    sun: IconSun,
};

/** Opening something in place (chevrons) and going somewhere else (arrows) never look alike. */
export const signIcons = {
    expand: IconChevronDown,
    collapse: IconChevronUp,
    back: IconArrowLeft,
    forward: IconArrowRight,
};

/** What a field, a value or a piece of content is. */
export const dataIcons = {
    at: IconAt,
    mail: IconMail,
    key: IconKey,
    user: IconUser,
    'user-plus': IconUserPlus,
    birthday: IconCake,
    calendar: IconCalendar,
    gender: IconGenderBigender,
    female: IconGenderFemale,
    male: IconGenderMale,
    genderless: IconGenderGenderless,
    photo: IconPhoto,
    posts: IconArticle,
    story: IconCircleDashed,
    album: IconLibraryPhoto,
    listing: IconTag,
    code: IconQrcode,
    devices: IconDevices,
    joined: IconClock,
    about: IconInfoCircle,
    'list-check': IconListCheck,
    'mail-check': IconMailCheck,
    'mail-forward': IconMailForward,
    everyone: IconWorld,
    brand: IconUsersGroup,
    personal: IconUserSquare,
    star: IconStar,
    heart: IconHeart,
    house: IconHome,
    briefcase: IconBriefcase,
    school: IconSchool,
    history: IconHistory,
};

/** How something stands. `StatusBadge` adds the words. */
export const statusIcons = {
    success: IconCircleCheck,
    done: IconCheck,
    pending: IconCircle,
    error: IconAlertTriangle,
    forbidden: IconBan,
    lock: IconLock,
    'caps-lock': IconArrowBigUp,
    loading: IconLoader2,
    online: IconWifi,
    offline: IconWifiOff,
    planned: IconHourglass,
    empty: IconInbox,
    unknown: IconQuestionMark,
};

/** Places of the portal: one per module and per page. */
export const sectionIcons = {
    home: IconHome,
    friends: IconUsers,
    circles: IconCircles,
    rss: IconRss,
    messages: IconMessage,
    groups: IconUsersGroup,
    videos: IconDeviceTv,
    market: IconBuildingStore,
    notifications: IconBell,
    saved: IconBookmark,
    settings: IconSettings,
    shield: IconShieldLock,
    privacy: IconShield,
    events: IconCalendarEvent,
    pages: IconFlag,
    forum: IconMessages,
    wiki: IconBook,
    places: IconMapPin,
    trips: IconPlane,
    learning: IconSchool,
    jobs: IconBriefcase,
    services: IconTool,
    shops: IconShoppingBag,
    articles: IconNews,
    polls: IconChartBar,
    plans: IconLayoutKanban,
    games: IconDeviceGamepad2,
    memories: IconHistory,
    wishlists: IconGift,
    goals: IconTarget,
    reminders: IconAlarm,
    journal: IconNotebook,
    dating: IconHeart,
    help: IconHelpCircle,
    contact: IconAddressBook,
    report: IconMessageReport,
    terms: IconFileText,
    rules: IconGavel,
    cookies: IconCookie,
    sections: IconApps,
    catalog: IconIcons,
    account: IconUserCircle,
    tasks: IconChecklist,
};

/** The one registry of icons: every icon in the interface is picked by one of these keys. */
export const iconGroups = {
    action: actionIcons,
    sign: signIcons,
    data: dataIcons,
    status: statusIcons,
    section: sectionIcons,
};

export const icons = { ...actionIcons, ...signIcons, ...dataIcons, ...statusIcons, ...sectionIcons };

export type IconName = keyof typeof icons;
export type AppIconName = IconName;

export const iconSizes = ['sm', 'md', 'lg'] as const;
export type IconSize = (typeof iconSizes)[number];

/** One line thickness for every glyph. */
export const ICON_STROKE = 1.75;

/** Glyphs that point along the reading direction and are mirrored in right-to-left layouts. Logos never are. */
export const directionalIcons: ReadonlySet<IconName> = new Set<IconName>([
    'back',
    'forward',
    'login',
    'logout',
    'send',
    'mail-forward',
    'collapse-menu',
    'expand-menu',
]);

export const isIconName = (name: string): name is IconName => Object.hasOwn(icons, name);

/**
 * Decorative unless it gets a `label`, which then is its accessible name. The colour is the
 * one of the text around it. A key nobody knows draws the question mark.
 */
export function AppIcon({
    name,
    label,
    size = 'md',
    className = '',
}: {
    name: IconName;
    label?: string;
    size?: IconSize;
    className?: string;
}) {
    const key: IconName = isIconName(name) ? name : 'unknown';
    const Glyph = icons[key];
    const mirrored = directionalIcons.has(key) ? 'app-icon-directional' : '';

    return (
        <Glyph
            className={`app-icon app-icon-${key} app-icon-size-${size} ${mirrored} ${className}`}
            stroke={ICON_STROKE}
            role={label ? 'img' : undefined}
            aria-label={label}
            aria-hidden={label ? undefined : true}
            focusable="false"
        />
    );
}
