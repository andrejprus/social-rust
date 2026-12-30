//! The changes of an account as its owner reads them, narrowed by type, stage and days.

use laravel::db::{self, Condition, col};
use laravel::pagination::Paginator;
use laravel::time::Timestamp;
use serde::Serialize;

use super::{ChangeStage, now};
use crate::domain::day_start;
use crate::models::AccountChange;

const PER_PAGE: u64 = 10;
/// A change that was left open until its time ran out.
const EXPIRED: &str = "expired";

/// Taken from the address as it is: a value nobody offers matches nothing.
#[derive(Debug, Default, Serialize)]
pub struct Filters {
    pub r#type: String,
    pub stage: String,
    pub from: String,
    pub to: String,
    pub zone: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub stage: String,
    pub old_email: String,
    pub new_email: String,
    pub at: Timestamp,
}

#[derive(Serialize)]
pub struct History {
    pub items: Vec<Entry>,
    /// Every change there is, whatever is filtered out.
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
}

fn matching(owner: u64, filters: &Filters) -> Condition {
    let nothing = || db::any(std::iter::empty::<Condition>());
    let open = || AccountChange::stage.is_in(ChangeStage::OPEN);
    let mut wanted = AccountChange::user_id.eq(owner);
    if !filters.r#type.is_empty() {
        wanted &= AccountChange::kind.eq(filters.r#type.as_str());
    }
    wanted = match filters.stage.as_str() {
        "" => wanted,
        EXPIRED => wanted & open() & col("account_changes.expires_at").le(now()),
        stage if ChangeStage::OPEN.contains(&stage) => {
            wanted & AccountChange::stage.eq(stage) & col("account_changes.expires_at").gt(now())
        }
        stage => wanted & AccountChange::stage.eq(stage),
    };
    if !filters.from.is_empty() {
        wanted = match day_start(&filters.from, 0, &filters.zone) {
            Some(start) => wanted & col("account_changes.created_at").ge(start),
            None => wanted & nothing(),
        };
    }
    if !filters.to.is_empty() {
        wanted = match day_start(&filters.to, 1, &filters.zone) {
            Some(end) => wanted & col("account_changes.created_at").lt(end),
            None => wanted & nothing(),
        };
    }

    wanted
}

pub async fn history_count(owner: u64, filters: &Filters) -> laravel::Result<u64> {
    AccountChange::query().filter(matching(owner, filters)).count().await
}

/// Newest first, a page at a time.
pub async fn history(owner: u64, filters: &Filters) -> laravel::Result<History> {
    let rows: Paginator<AccountChange> = AccountChange::query()
        .filter(matching(owner, filters))
        .latest(AccountChange::id)
        .paginate(PER_PAGE)
        .await?
        .with_query_string();
    let (previous, next) = (rows.previous_page_url(), rows.next_page_url());
    let items = rows
        .into_items()
        .into_iter()
        .map(|change| {
            let ran_out = ChangeStage::OPEN.contains(&change.stage.as_str()) && change.expires_at <= now();
            Entry {
                id: change.public_id,
                kind: change.kind,
                stage: if ran_out { EXPIRED.to_owned() } else { change.stage },
                old_email: change.old_value,
                new_email: change.new_value,
                at: change.created_at,
            }
        })
        .collect();

    Ok(History {
        items,
        total: history_count(owner, &Filters::default()).await?,
        previous,
        next,
    })
}
