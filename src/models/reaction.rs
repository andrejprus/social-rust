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
