//! The same rules as query conditions, for lists, searches and counts. They must be applied
//! before anything is counted, sorted or paginated. Only known stored values let a row
//! through, so an unknown one drops out as `decide` would deny it.

use laravel::db::{self, Condition, col};

use crate::domain::privacy::profile::ProfilePart;
use crate::domain::{accounts, blocking, circles, friends};
use crate::models::Audience;

/// What each row's owner counts the viewer as. The modules that know pass their own
/// subquery conditions; while there are none, nothing matches.
pub struct Memberships {
    pub friend: Condition,
    pub close: Condition,
    pub listed: Condition,
    /// The rows that keep this viewer out by an exclusion; for a signed-out visitor, the
    /// rows that have any exclusion at all.
    pub denied: Condition,
}

impl Default for Memberships {
    fn default() -> Self {
        let nothing = || db::any(std::iter::empty::<Condition>());

        Self {
            friend: nothing(),
            close: nothing(),
            listed: nothing(),
            denied: nothing(),
        }
    }
}

/// The owners, in `column`, who pinned `viewer` as a close friend.
fn pinned_by(column: &str, viewer: u64) -> Condition {
    col(column).is_in(
        db::table("relationship_prefs")
            .select(["owner_id"])
            .filter(col("relationship_prefs.other_id").eq(viewer) & col("relationship_prefs.pinned").eq(true)),
    )
}

impl Memberships {
    /// What the owners in `column` count this viewer as. Lists and exclusions are added by
    /// the module whose items are asked about.
    pub fn of(column: &str, viewer: u64) -> Self {
        // A restricted circle takes back what friendship would open.
        let friend = || friends::ids_condition(column, viewer) & !circles::restricting(column, viewer);

        Self {
            friend: friend(),
            close: friend() & pinned_by(column, viewer),
            ..Self::default()
        }
    }
}

/// Whether the viewer's own address is confirmed: until then what is for members is not for them.
fn confirmed(viewer: u64) -> Condition {
    db::exists(
        db::table("users")
            .filter(col("users.id").eq(viewer))
            .filter(col("users.email_verified_at").is_not_null()),
    )
}

/// The accounts that are shown to others.
fn visible_owner(column: &str) -> Condition {
    col(column).is_in(db::table("users").select(["id"]).filter(accounts::visible()))
}

/// The owners who are in limited mode, whose items only friends see.
fn limited_owner(column: &str) -> Condition {
    col(column).is_in(
        db::table("privacy_settings")
            .select(["user_id"])
            .filter(col("privacy_settings.limited_mode").eq(true)),
    )
}

/// The owners with no block between them and the viewer. Part of every scope, so that no
/// module can leave it out.
fn unblocked(owner: &str, viewer: u64) -> Condition {
    let (mine, theirs) = blocking::hidden_from(viewer);

    !col(owner).is_in(mine) & !col(owner).is_in(theirs)
}

/// Which rows of an item table `viewer` may see, by the owner and audience columns.
pub fn audience_condition(owner: &str, audience: &str, viewer: Option<u64>, is: Memberships) -> Condition {
    let is_one_of = |audiences: &[Audience]| {
        col(audience).is_in(audiences.iter().copied().map(Audience::as_str).collect::<Vec<_>>())
    };
    let Some(viewer) = viewer else {
        return visible_owner(owner) & is_one_of(&[Audience::Everyone]) & !limited_owner(owner) & !is.denied;
    };
    let others = is_one_of(&[Audience::Everyone])
        | (is_one_of(&[Audience::Members]) & confirmed(viewer))
        | (is_one_of(&[Audience::Friends]) & is.friend.clone())
        | (is_one_of(&[Audience::Close]) & is.close)
        | (is_one_of(&[Audience::Custom]) & is.listed & !circles::restricting(owner, viewer));

    let open = (!limited_owner(owner) | is.friend) & !is.denied;

    col(owner).eq(viewer) | (visible_owner(owner) & others & open & unblocked(owner, viewer))
}

/// Which profiles `viewer` may see the card of, over the `profiles` table.
pub fn readable_profiles(viewer: Option<u64>) -> Condition {
    let entries = || {
        db::table("audience_member_entries")
            .filter(col("audience_member_entries.user_id").eq(col("profiles.user_id")))
            .filter(col("audience_member_entries.subject_type").eq("profile_card"))
            .filter(col("audience_member_entries.subject_id").eq(0))
            .filter(col("audience_member_entries.ability").ne("comment"))
    };
    let allows = col("audience_member_entries.ability").eq("view") & col("audience_member_entries.effect").eq("allow");
    let keeps_out = !allows.clone();
    let card = |audience: Audience| col("profiles.card_audience").eq(audience.as_str());
    let Some(viewer) = viewer else {
        // Any exclusion hides it from signed-out visitors, or the excluded would only sign out.
        return visible_owner("profiles.user_id") & card(Audience::Everyone) & !db::exists(entries().filter(keeps_out));
    };
    let mine = || entries().filter(col("audience_member_entries.member_id").eq(viewer));
    let is = Memberships::of("profiles.user_id", viewer);
    let others = (card(Audience::Everyone)
        | (card(Audience::Members) & confirmed(viewer))
        | (card(Audience::Friends) & is.friend)
        | (card(Audience::Close) & is.close)
        | (card(Audience::Custom)
            & db::exists(mine().filter(allows))
            & !circles::restricting("profiles.user_id", viewer)))
        & !db::exists(mine().filter(keeps_out));

    col("profiles.user_id").eq(viewer)
        | (visible_owner("profiles.user_id") & others & unblocked("profiles.user_id", viewer))
}

/// Which profiles let `viewer` see `part`: the card, then the part with its own audience and
/// exclusions. Searches, filters and suggestions ask here before anything is matched.
pub fn readable_part(part: ProfilePart, viewer: u64) -> Condition {
    let entries = db::table("audience_member_entries")
        .select(["user_id"])
        .filter(col("audience_member_entries.subject_type").eq(part.subject_type()))
        .filter(col("audience_member_entries.subject_id").eq(0))
        .filter(col("audience_member_entries.member_id").eq(viewer))
        .filter(
            col("audience_member_entries.ability").ne("comment")
                & !(col("audience_member_entries.ability").eq("view")
                    & col("audience_member_entries.effect").eq("allow")),
        );
    let is = Memberships {
        denied: col("profiles.user_id").is_in(entries),
        ..Memberships::of("profiles.user_id", viewer)
    };

    readable_profiles(Some(viewer)) & audience_condition("profiles.user_id", part.column(), Some(viewer), is)
}
