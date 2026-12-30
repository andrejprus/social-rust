use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

/// One sign one reader left on a post or a reply.
#[model]
pub struct Reaction {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub target_type: String,
    pub target_id: u64,
    #[default]
    pub set_id: i64,
    pub item_key: String,
    pub slot: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model(table = "reaction_prefs")]
pub struct ReactionPrefs {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub preferred_key: String,
    pub visible_to: String,
    pub show_counts: bool,
    pub hide_until_voted: bool,
    pub animate: bool,
    pub vibrate: bool,
    pub in_activity: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Reaction)]
pub struct ReactionFactory;

/// A like on the post numbered one; tests name the target they mean.
impl ReactionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Reaction> {
        create!(Reaction {
            user: User::factory(),
            target_type: "post".to_owned(),
            target_id: 1_u64,
            item_key: "like".to_owned(),
            slot: "one".to_owned(),
        })
    }
}

#[factory(ReactionPrefs)]
pub struct ReactionPrefsFactory;

/// The settings an account starts with.
impl ReactionPrefsFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ReactionPrefs> {
        create!(ReactionPrefs {
            user: User::factory(),
            preferred_key: "like".to_owned(),
            visible_to: "only_me".to_owned(),
            show_counts: true,
            hide_until_voted: false,
            animate: true,
            vibrate: false,
            in_activity: false,
        })
    }
}

/// One version of a set of signs.
#[model]
pub struct ReactionSet {
    pub id: u64,
    pub key: String,
    #[default]
    pub version: i64,
    pub name: String,
    #[default]
    pub section: String,
    pub post_types: String,
    #[default]
    pub allows_multiple: bool,
    pub neutral_key: Option<String>,
    pub published_at: Option<Timestamp>,
    pub closed_at: Option<Timestamp>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ReactionItem {
    pub id: u64,
    pub set_id: u64,
    pub key: String,
    pub label: String,
    pub image_path: String,
    pub image_hash: String,
    #[default]
    pub warnings: String,
    #[default]
    pub position: i64,
    pub quick_position: Option<i64>,
    pub retired_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct ReactionSetAssignment {
    pub id: u64,
    pub set_id: u64,
    #[default]
    pub section: String,
    pub post_type: String,
    pub starts_at: Timestamp,
    pub ends_at: Option<Timestamp>,
    pub created_by: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct PostReactionSet {
    pub id: u64,
    pub post_id: u64,
    pub set_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(ReactionSet)]
pub struct ReactionSetFactory;

/// A published set; `draft` and `closed` are its other states.
impl ReactionSetFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ReactionSet> {
        create!(ReactionSet {
            key: laravel::str::random(16),
            version: 1_i64,
            name: fake.word(),
            post_types: "text,image,mixed,poll".to_owned(),
            published_at: Some(laravel::now().timestamp()),
        })
    }

    pub fn draft(self) -> Self {
        self.state(|set, _| set.published_at(None::<Timestamp>))
    }

    pub fn closed(self) -> Self {
        self.state(|set, _| set.closed_at(Some(laravel::now().timestamp())))
    }
}

#[factory(ReactionItem)]
pub struct ReactionItemFactory;

/// An item without a picture file; a test names the set it means.
impl ReactionItemFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ReactionItem> {
        create!(ReactionItem {
            set_id: 1_u64,
            key: laravel::str::random(8),
            label: fake.word(),
            image_path: "badges/missing.png".to_owned(),
            image_hash: laravel::str::random(32),
        })
    }

    pub fn retired(self) -> Self {
        self.state(|item, _| item.retired_at(Some(laravel::now().timestamp())))
    }
}
