use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};

use crate::models::User;

/// How one account arranged its navigation. An account without a row has the defaults.
#[model]
pub struct NavigationPreference {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// Module keys in the chosen order, separated by commas.
    #[default]
    pub pinned: String,
    #[default]
    pub sidebar_collapsed: bool,
    pub sidebar_width: String,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,
}

#[factory(NavigationPreference)]
pub struct NavigationPreferenceFactory;

impl NavigationPreferenceFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<NavigationPreference> {
        create!(NavigationPreference {
            user: User::factory(),
            pinned: "events,forum",
            sidebar_collapsed: false,
            sidebar_width: "standard",
        })
    }

    pub fn collapsed(self) -> Self {
        self.state(|preference, _| preference.sidebar_collapsed(true))
    }

    /// Pins and a width that no version of the site offers.
    pub fn outdated(self) -> Self {
        self.state(|preference, _| preference.pinned("retired_module,events").sidebar_width("huge"))
    }
}
