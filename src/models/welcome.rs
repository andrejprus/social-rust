use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::User;

#[model]
pub struct WelcomeState {
    pub id: u64,
    pub user_id: u64,
    #[belongs_to]
    pub user: BelongsTo<User>,
    pub step: String,
    pub done: String,
    pub return_to: String,
    #[default]
    pub empty_feed: bool,
    pub opened_at: Option<Timestamp>,
    pub skipped_at: Option<Timestamp>,
    pub completed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(WelcomeState)]
pub struct WelcomeStateFactory;

impl WelcomeStateFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<WelcomeState> {
        create!(WelcomeState {
            user: User::factory(),
            step: "hello",
            done: "",
            return_to: "feed",
        })
    }

    pub fn completed(self) -> Self {
        self.state(|row, _| row.completed_at(laravel::now().timestamp()))
    }
}
