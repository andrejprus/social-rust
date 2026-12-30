use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Post;

/// One view of a post, or one press of a link in it.
#[model]
pub struct ViewEvent {
    pub id: u64,
    /// Made by the browser and kept over retries.
    pub event_id: String,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    /// Nobody for a signed-out guest.
    pub reader_id: Option<u64>,
    pub kind: String,
    pub source: String,
    #[default]
    pub follower: bool,
    #[default]
    pub repeat: bool,
    /// A link pressed after the end of the post was reached.
    #[default]
    pub after_end: bool,
    pub revision_id: Option<u64>,
    pub day: String,
    pub occurred_at: Timestamp,
    /// Already worked into the daily numbers.
    #[default]
    pub counted: bool,
}

/// What one post reached on one day, from one source or from all of them.
#[model(table = "daily_reach")]
pub struct DailyReach {
    pub id: u64,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub day: String,
    pub source: String,
    #[default]
    pub impressions: i64,
    #[default]
    pub repeats: i64,
    #[default]
    pub opens: i64,
    #[default]
    pub readers: i64,
    /// Impressions of signed-out guests, who cannot be told apart.
    #[default]
    pub guests: i64,
    #[default]
    pub outside: i64,
    #[default]
    pub complete: bool,
    pub closed_readers: Option<i64>,
    pub revised_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// How far one visit of a post got.
#[model]
pub struct ReadingSession {
    pub id: u64,
    pub session_id: String,
    pub post_id: u64,
    #[belongs_to]
    pub post: BelongsTo<Post>,
    pub reader_id: Option<u64>,
    pub day: String,
    pub source: String,
    pub mode: String,
    #[default]
    pub active_ms: i64,
    #[default]
    pub blocks: i64,
    #[default]
    pub deepest: i64,
    #[default]
    pub middle: bool,
    #[default]
    pub finished: bool,
    #[default]
    pub jumped: bool,
    pub first_heading_ms: Option<i64>,
    pub returns: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(ViewEvent)]
pub struct ViewEventFactory;

impl ViewEventFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ViewEvent> {
        create!(ViewEvent {
            event_id: laravel::str::random(32),
            post: Post::factory(),
            reader_id: None,
            kind: "view",
            source: "feed",
            day: "2026-01-15",
            occurred_at: laravel::now().timestamp(),
        })
    }
}

#[factory(DailyReach)]
pub struct DailyReachFactory;

impl DailyReachFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<DailyReach> {
        create!(DailyReach {
            post: Post::factory(),
            day: "2026-01-15",
            source: "all",
        })
    }
}

#[factory(ReadingSession)]
pub struct ReadingSessionFactory;

impl ReadingSessionFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ReadingSession> {
        create!(ReadingSession {
            session_id: laravel::str::random(32),
            post: Post::factory(),
            reader_id: None,
            day: "2026-01-15",
            source: "page",
            mode: "page",
            returns: "{}",
        })
    }
}
