//! What the interface links to. It is built on the server for one visitor, so a page never
//! receives the address of something that visitor may not open.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::config::navigation::NavigationConfig;
use crate::domain::posts::mentions;
use crate::domain::profiles::{self, Account};
use crate::domain::welcome;
use crate::models::NavigationPreference;

/// How far the visitor has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Guest,
    /// Signed in, with the address unconfirmed or the questionnaire unfinished.
    SignedIn,
    Member,
}

impl Access {
    pub fn of(account: Option<&Account>) -> Self {
        match account {
            None => Self::Guest,
            Some(account) if account.verified && account.handle.is_some() => Self::Member,
            Some(_) => Self::SignedIn,
        }
    }
}

/// One thing that can be opened; its words are `nav.<key>` in the translation file.
#[derive(Clone, Debug, Serialize)]
pub struct Item {
    pub key: &'static str,
    pub path: String,
    pub icon: &'static str,
}

struct Link {
    key: &'static str,
    path: &'static str,
    icon: &'static str,
}

impl Link {
    fn item(&self) -> Item {
        Item {
            key: self.key,
            path: self.path.to_owned(),
            icon: self.icon,
        }
    }
}

/// Every module of the portal, the main tabs first. `/sections` and the menu list these.
const MODULES: &[Link] = &[
    Link {
        key: "home",
        path: "/feed",
        icon: "home",
    },
    Link {
        key: "people",
        path: "/people",
        icon: "user-search",
    },
    Link {
        key: "friends",
        path: "/friends",
        icon: "friends",
    },
    Link {
        key: "videos",
        path: "/videos",
        icon: "videos",
    },
    Link {
        key: "marketplace",
        path: "/marketplace",
        icon: "market",
    },
    Link {
        key: "groups",
        path: "/groups",
        icon: "groups",
    },
    Link {
        key: "messages",
        path: "/messages",
        icon: "messages",
    },
    Link {
        key: "saved",
        path: "/saved",
        icon: "saved",
    },
    Link {
        key: "insights",
        path: "/insights",
        icon: "chart-line",
    },
    Link {
        key: "events",
        path: "/events",
        icon: "events",
    },
    Link {
        key: "pages",
        path: "/pages",
        icon: "pages",
    },
    Link {
        key: "forum",
        path: "/forum",
        icon: "forum",
    },
    Link {
        key: "discussions",
        path: "/discussions",
        icon: "discussions",
    },
    Link {
        key: "wiki",
        path: "/wiki",
        icon: "wiki",
    },
    Link {
        key: "places",
        path: "/places",
        icon: "places",
    },
    Link {
        key: "trips",
        path: "/trips",
        icon: "trips",
    },
    Link {
        key: "learning",
        path: "/learning",
        icon: "learning",
    },
    Link {
        key: "jobs",
        path: "/jobs",
        icon: "jobs",
    },
    Link {
        key: "services",
        path: "/services",
        icon: "services",
    },
    Link {
        key: "shops",
        path: "/shops",
        icon: "shops",
    },
    Link {
        key: "photos",
        path: "/photos",
        icon: "album",
    },
    Link {
        key: "stories",
        path: "/stories",
        icon: "story",
    },
    Link {
        key: "articles",
        path: "/articles",
        icon: "articles",
    },
    Link {
        key: "polls",
        path: "/polls",
        icon: "polls",
    },
    Link {
        key: "plans",
        path: "/plans",
        icon: "plans",
    },
    Link {
        key: "games",
        path: "/games",
        icon: "games",
    },
    Link {
        key: "memories",
        path: "/memories",
        icon: "memories",
    },
    Link {
        key: "wishlists",
        path: "/wishlists",
        icon: "wishlists",
    },
    Link {
        key: "goals",
        path: "/goals",
        icon: "goals",
    },
    Link {
        key: "reminders",
        path: "/reminders",
        icon: "reminders",
    },
    Link {
        key: "journal",
        path: "/journal",
        icon: "journal",
    },
    Link {
        key: "dating",
        path: "/dating",
        icon: "dating",
    },
];

/// The tabs of the main navigation.
const TABS: [&str; 5] = ["home", "people", "videos", "marketplace", "groups"];
/// What one uses rather than browses; listed apart from the sections.
const SERVICE: [&str; 3] = ["friends", "messages", "saved"];

/// What the Create menu starts, each with the module it belongs to.
const CREATE: &[(&str, Link)] = &[
    (
        "home",
        Link {
            key: "create_post",
            path: "/posts/create",
            icon: "posts",
        },
    ),
    (
        "stories",
        Link {
            key: "create_story",
            path: "/create/story",
            icon: "story",
        },
    ),
    (
        "photos",
        Link {
            key: "create_photo",
            path: "/create/photo",
            icon: "photo",
        },
    ),
    (
        "groups",
        Link {
            key: "create_group",
            path: "/create/group",
            icon: "groups",
        },
    ),
    (
        "events",
        Link {
            key: "create_event",
            path: "/create/event",
            icon: "events",
        },
    ),
    (
        "marketplace",
        Link {
            key: "create_listing",
            path: "/create/listing",
            icon: "listing",
        },
    ),
];

/// The Help column, open to everyone.
const HELP: &[Link] = &[
    Link {
        key: "about",
        path: "/about",
        icon: "about",
    },
    Link {
        key: "help",
        path: "/help",
        icon: "help",
    },
    Link {
        key: "contact",
        path: "/contact",
        icon: "contact",
    },
    Link {
        key: "report",
        path: "/report",
        icon: "report",
    },
];

/// The Rules column, open to everyone.
const RULES: &[Link] = &[
    Link {
        key: "terms",
        path: "/terms",
        icon: "terms",
    },
    Link {
        key: "privacy_policy",
        path: "/privacy",
        icon: "privacy",
    },
    Link {
        key: "community_rules",
        path: "/community-rules",
        icon: "rules",
    },
    Link {
        key: "cookies",
        path: "/cookies",
        icon: "cookies",
    },
];

/// The Account column of a visitor without an account.
const GUEST_ACCOUNT: &[Link] = &[
    Link {
        key: "login",
        path: "/login",
        icon: "login",
    },
    Link {
        key: "register",
        path: "/register",
        icon: "user-plus",
    },
    Link {
        key: "forgot_password",
        path: "/forgot-password",
        icon: "key",
    },
];

/// The Account column until the address is confirmed and the questionnaire finished.
const UNFINISHED_ACCOUNT: &[Link] = &[
    Link {
        key: "onboarding",
        path: "/onboarding",
        icon: "list-check",
    },
    Link {
        key: "security",
        path: "/settings/security",
        icon: "key",
    },
];

/// The same while the address is unconfirmed: confirming it, the sessions and leaving.
const UNCONFIRMED_ACCOUNT: &[Link] = &[
    Link {
        key: "confirm_email",
        path: "/email/verify",
        icon: "mail-check",
    },
    Link {
        key: "sessions",
        path: "/settings/sessions",
        icon: "devices",
    },
    Link {
        key: "delete_account",
        path: "/settings/delete-account",
        icon: "delete",
    },
];

/// The Account column of a member, after the profile itself.
const MEMBER_ACCOUNT: &[Link] = &[
    Link {
        key: "welcome",
        path: "/welcome",
        icon: "home",
    },
    Link {
        key: "friends",
        path: "/friends",
        icon: "friends",
    },
    Link {
        key: "invitations",
        path: "/invitations",
        icon: "send",
    },
    Link {
        key: "settings",
        path: "/settings/profile",
        icon: "settings",
    },
    Link {
        key: "privacy",
        path: "/settings/privacy",
        icon: "lock",
    },
    Link {
        key: "security",
        path: "/settings/security",
        icon: "key",
    },
];

/// The widths of the sidebar. Steps, since no style is written from a number.
pub const WIDTHS: [&str; 3] = ["narrow", "standard", "wide"];
/// More pins than this would be the list of all sections again.
pub const MAX_PINS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sidebar {
    pub collapsed: bool,
    pub width: &'static str,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            collapsed: false,
            width: WIDTHS[1],
        }
    }
}

/// The keys that name a module of the portal, each once, in the order given. The tabs are
/// always in view, so they are never pinned.
pub fn known_pins<'a>(keys: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut pins: Vec<&'static str> = Vec::new();
    for key in keys {
        if let Some(module) = MODULES.iter().find(|module| module.key == key)
            && !TABS.contains(&module.key)
            && !pins.contains(&module.key)
        {
            pins.push(module.key);
        }
    }

    pins
}

/// What to do with one pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PinAction {
    Pin,
    Unpin,
    Up,
    Down,
}

/// Applies one action to the stored pins. A pin of a switched off module is not on the screen,
/// so it neither counts against the limit nor takes part in the order, and it stays stored.
pub fn apply_pin(pins: &mut Vec<&'static str>, key: &str, action: PinAction, shown: impl Fn(&str) -> bool) {
    let at = pins.iter().position(|pin| *pin == key);
    match (action, at) {
        (PinAction::Pin, None) if pins.iter().filter(|pin| shown(pin)).count() < MAX_PINS => {
            pins.extend(known_pins([key]));
        }
        (PinAction::Unpin, Some(at)) => {
            pins.remove(at);
        }
        (PinAction::Up, Some(at)) => {
            if let Some(other) = pins[..at].iter().rposition(|pin| shown(pin)) {
                pins.swap(at, other);
            }
        }
        (PinAction::Down, Some(at)) => {
            if let Some(other) = pins[at + 1..].iter().position(|pin| shown(pin)) {
                pins.swap(at, at + 1 + other);
            }
        }
        _ => {}
    }
}

/// The pins and the sidebar of one account. A pin of a module that is switched off is kept
/// but not shown; a value nobody offers falls back to the default.
async fn arrangement(user: u64) -> laravel::Result<(Vec<Item>, Sidebar)> {
    let Some(stored) = NavigationPreference::first_where(NavigationPreference::user_id.eq(user)).await? else {
        return Ok((Vec::new(), Sidebar::default()));
    };
    let mut pins = modules(&known_pins(stored.pinned.split(',')));
    pins.truncate(MAX_PINS);
    let sidebar = Sidebar {
        collapsed: stored.sidebar_collapsed,
        width: WIDTHS
            .into_iter()
            .find(|width| *width == stored.sidebar_width)
            .unwrap_or(WIDTHS[1]),
    };

    Ok((pins, sidebar))
}

/// One change of the arrangement. What is left out stays as it is.
#[derive(Debug, Default)]
pub struct Change {
    pub pin: Option<(String, PinAction)>,
    pub collapsed: Option<bool>,
    pub width: Option<String>,
}

/// Applies what the owner changed to what is stored, so that two quick changes, or two tabs,
/// do not undo each other. Returns `false`, changing nothing, for a width nobody offers.
pub async fn arrange(user: u64, change: &Change) -> laravel::Result<bool> {
    let width = match &change.width {
        Some(wanted) => match WIDTHS.into_iter().find(|offered| offered == wanted) {
            Some(width) => Some(width),
            None => return Ok(false),
        },
        None => None,
    };
    db::transaction(async |_| {
        let stored = NavigationPreference::first_where(NavigationPreference::user_id.eq(user)).await?;
        let mut pins = known_pins(stored.iter().flat_map(|stored| stored.pinned.split(',')));
        if let Some((key, action)) = &change.pin {
            apply_pin(&mut pins, key, *action, enabled);
        }
        let pinned = pins.join(",");
        let defaults = Sidebar::default();
        match stored {
            Some(mut stored) => {
                let collapsed = change.collapsed.unwrap_or(stored.sidebar_collapsed);
                let width = width.map_or_else(|| stored.sidebar_width.clone(), str::to_owned);
                update!(stored {
                    pinned: pinned.clone(),
                    sidebar_collapsed: collapsed,
                    sidebar_width: width,
                })
                .await?;
            }
            None => {
                create!(NavigationPreference {
                    user_id: user,
                    pinned: pinned.clone(),
                    sidebar_collapsed: change.collapsed.unwrap_or(defaults.collapsed),
                    sidebar_width: width.unwrap_or(defaults.width),
                })
                .await?;
            }
        }

        Ok(())
    })
    .await?;

    Ok(true)
}

/// The list beside the settings screens that need the finished questionnaire.
const PERSONAL_SETTINGS: &[Link] = &[
    Link {
        key: "profile",
        path: "/settings/profile",
        icon: "user",
    },
    Link {
        key: "presence",
        path: "/settings/presence",
        icon: "circle-dot",
    },
    Link {
        key: "background",
        path: "/settings/profile/background",
        icon: "school",
    },
    Link {
        key: "name",
        path: "/settings/name",
        icon: "at",
    },
    Link {
        key: "privacy",
        path: "/settings/privacy",
        icon: "lock",
    },
    Link {
        key: "feed",
        path: "/settings/feed",
        icon: "feed",
    },
    Link {
        key: "notifications",
        path: "/settings/notifications",
        icon: "bell-cog",
    },
    Link {
        key: "deliveries",
        path: "/settings/notifications/deliveries",
        icon: "mail-fast",
    },
    Link {
        key: "reactions",
        path: "/settings/reactions",
        icon: "react",
    },
    Link {
        key: "friends",
        path: "/settings/friends",
        icon: "friends",
    },
    Link {
        key: "blocks",
        path: "/settings/blocks",
        icon: "forbidden",
    },
];
/// The settings of the account itself, once its address is confirmed.
const ACCOUNT_SETTINGS: &[Link] = &[
    Link {
        key: "security",
        path: "/settings/security",
        icon: "key",
    },
    Link {
        key: "sessions",
        path: "/settings/sessions",
        icon: "devices",
    },
    Link {
        key: "two_factor",
        path: "/settings/two-factor",
        icon: "shield",
    },
    Link {
        key: "delete_account",
        path: "/settings/delete-account",
        icon: "delete",
    },
];

/// The settings an unconfirmed account keeps.
const UNCONFIRMED_SETTINGS: [&str; 2] = ["sessions", "delete_account"];

fn unconfirmed(account: Option<&Account>) -> bool {
    account.is_some_and(|account| !account.verified)
}

fn settings(access: Access, account: Option<&Account>) -> Vec<Item> {
    match access {
        Access::Member => all(PERSONAL_SETTINGS)
            .into_iter()
            .chain(all(ACCOUNT_SETTINGS))
            .collect(),
        Access::SignedIn if unconfirmed(account) => all(ACCOUNT_SETTINGS)
            .into_iter()
            .filter(|item| UNCONFIRMED_SETTINGS.contains(&item.key))
            .collect(),
        Access::SignedIn => all(ACCOUNT_SETTINGS),
        Access::Guest => Vec::new(),
    }
}

#[derive(Debug, Serialize)]
pub struct Footer {
    pub sections: Vec<Item>,
    pub account: Vec<Item>,
    pub help: Vec<Item>,
    pub rules: Vec<Item>,
}

#[derive(Debug, Serialize)]
pub struct Navigation {
    pub tabs: Vec<Item>,
    pub service: Vec<Item>,
    pub modules: Vec<Item>,
    /// The sections the member keeps at hand, in their order.
    pub pinned: Vec<Item>,
    pub sidebar: Sidebar,
    pub create: Vec<Item>,
    pub account: Vec<Item>,
    /// The settings screens; their words are `settings.<key>`.
    pub settings: Vec<Item>,
    /// Who the member acts as. Organisations are not built, so this is always oneself.
    pub context: Option<Item>,
    /// What is still open on the account: real items only, so the count is never invented.
    pub tasks: Vec<Item>,
    /// The introduction while it is on: `true` until it was opened, to mark it as new.
    pub welcome: Option<bool>,
    pub footer: Footer,
}

/// Whether a module stays on beside the switched off ones. The feed cannot be switched off:
/// it is where one lands.
pub fn allowed(module: &str, disabled: &[String]) -> bool {
    module == "home" || !disabled.iter().any(|key| key == module)
}

/// Whether the module is switched on.
pub fn enabled(module: &str) -> bool {
    allowed(module, &laravel::config().section::<NavigationConfig>().disabled)
}

/// The sections that can be pinned: every module that is on and is not a tab already.
pub fn pinnable() -> Vec<Item> {
    MODULES
        .iter()
        .filter(|module| enabled(module.key) && !TABS.contains(&module.key))
        .map(Link::item)
        .collect()
}

fn modules(keys: &[&str]) -> Vec<Item> {
    keys.iter()
        .filter(|key| enabled(key))
        .filter_map(|key| MODULES.iter().find(|module| module.key == *key))
        .map(Link::item)
        .collect()
}

/// Every link of the list, without those of switched off modules.
fn all(links: &[Link]) -> Vec<Item> {
    links.iter().filter(|link| enabled(link.key)).map(Link::item).collect()
}

fn account_links(access: Access, account: Option<&Account>) -> Vec<Item> {
    match (access, account) {
        (Access::Member, Some(account)) => std::iter::once(Item {
            key: "profile",
            path: format!("/profiles/{}", account.id),
            icon: "user",
        })
        .chain(all(MEMBER_ACCOUNT))
        .collect(),
        (Access::SignedIn, _) if unconfirmed(account) => all(UNCONFIRMED_ACCOUNT),
        (Access::SignedIn, _) => all(UNFINISHED_ACCOUNT),
        _ => all(GUEST_ACCOUNT),
    }
}

pub async fn tasks(account: &Account) -> laravel::Result<Vec<Item>> {
    let bio = profiles::find(account.id).await?.and_then(|profile| profile.bio);
    let open = [
        (
            account.avatar_url.is_none(),
            Link {
                key: "add_photo",
                path: "/settings/profile",
                icon: "photo",
            },
        ),
        (
            bio.is_none_or(|bio| bio.trim().is_empty()),
            Link {
                key: "write_bio",
                path: "/settings/profile",
                icon: "about",
            },
        ),
        (
            !account.two_factor,
            Link {
                key: "enable_two_factor",
                path: "/settings/two-factor",
                icon: "shield",
            },
        ),
    ];

    let answers = (
        mentions::waiting(account.id).await? > 0,
        Link {
            key: "review_mentions",
            path: "/posts/mentions",
            icon: "at",
        },
    );

    Ok(open
        .into_iter()
        .chain([answers])
        .filter(|(missing, _)| *missing)
        .map(|(_, link)| link.item())
        .collect())
}

/// The navigation of one visitor.
pub async fn build(account: Option<&Account>) -> laravel::Result<Navigation> {
    let access = Access::of(account);
    let member = access == Access::Member;
    let tabs = if member { modules(&TABS) } else { Vec::new() };
    let (pinned, sidebar) = match account {
        Some(account) if member => arrangement(account.id).await?,
        _ => (Vec::new(), Sidebar::default()),
    };
    let tasks = match account {
        Some(account) if member => tasks(account).await?,
        _ => Vec::new(),
    };
    let sections = tabs.clone();
    let welcome = match account {
        Some(account) if member => {
            let hint = welcome::hint(account.id).await?;
            hint.running.then_some(hint.fresh)
        }
        _ => None,
    };

    Ok(Navigation {
        settings: settings(access, account),
        pinned,
        sidebar,
        service: if member { modules(&SERVICE) } else { Vec::new() },
        modules: if member {
            MODULES
                .iter()
                .filter(|module| enabled(module.key))
                .map(Link::item)
                .collect()
        } else {
            Vec::new()
        },
        create: if member {
            CREATE
                .iter()
                .filter(|(module, _)| enabled(module))
                .map(|(_, link)| link.item())
                .collect()
        } else {
            Vec::new()
        },
        account: account_links(access, account),
        context: (member && enabled("pages")).then(|| Item {
            key: "personal",
            path: "/pages".to_owned(),
            icon: "personal",
        }),
        tasks,
        welcome,
        footer: Footer {
            sections,
            account: account_links(access, account),
            help: all(HELP),
            rules: all(RULES),
        },
        tabs,
    })
}
