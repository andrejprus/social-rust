//! What the author is shown about an audience before or after publishing: who is in it, how
//! one person stands and what a signed-out visitor gets. Nothing here is for readers.

use laravel::db::{self, col};
use laravel::pagination::Paginator;
use serde::Serialize;

use super::audience::{self, Choice, Reach};
use crate::domain::friends::{self, PersonSummary};
use crate::domain::privacy::reach::{Crowd, Known};
use crate::domain::privacy::{Reason, Relation, decide, policy};
use crate::domain::{accounts, blocking};
use crate::models::{Audience, User};

const PER_PAGE: u64 = 20;

/// How one named person stands to the choice.
#[derive(Debug, Serialize)]
pub struct Person {
    pub person: PersonSummary,
    pub allowed: bool,
    pub reason: Reason,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub reach: Reach,
    /// Somebody besides the author was meant to read it and nobody can.
    pub empty: bool,
    pub people: Vec<PersonSummary>,
    /// Readers of this page who do not show their card to the author.
    pub hidden: u64,
    pub total: u64,
    pub previous: Option<String>,
    pub next: Option<String>,
    pub person: Option<Person>,
    pub fingerprint: String,
}

/// The accounts the choice lets in, by name, without those the author blocks. The pages and
/// their total ignore who hides their card, so that no number moves when somebody blocks the
/// author; `shown` then leaves such a name out, the same as for any closed card.
async fn members(author: u64, crowd: &Crowd) -> laravel::Result<Paginator<User>> {
    let nobody = db::any(std::iter::empty::<db::Condition>());
    let listed = match crowd {
        Crowd::AllBut(out) if out.is_empty() => User::id.ne(author),
        Crowd::AllBut(out) => User::id.ne(author) & !User::id.is_in(out.iter().copied().collect::<Vec<_>>()),
        Crowd::Only(people) if people.is_empty() => nobody,
        Crowd::Only(people) => User::id.ne(author) & User::id.is_in(people.iter().copied().collect::<Vec<_>>()),
    };

    Ok(User::query()
        .filter(listed)
        .filter(accounts::visible())
        .filter(!col("users.id").is_in(blocking::blocked_ids(author)))
        .order_by(User::name)
        .order_by(User::id)
        .paginate(PER_PAGE)
        .await?
        .with_query_string())
}

/// Of one page of readers, those the author already knows or whose card they may see.
async fn shown(author: u64, ids: &[u64], named: &[u64]) -> laravel::Result<Vec<u64>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let visible: Vec<u64> = User::query()
        .filter(User::id.is_in(ids.to_vec()))
        .filter(db::any([
            friends::ids_condition("users.id", author),
            friends::shown_to("users.id", author),
            User::id.is_in(named.iter().copied().chain([0]).collect::<Vec<_>>()),
        ]))
        .get()
        .await?
        .iter()
        .map(|user| user.id)
        .collect();

    Ok(ids.iter().copied().filter(|id| visible.contains(id)).collect())
}

/// `person` is looked up only among those the author knows: friends and people the choice
/// already names.
pub async fn preview(author: u64, choice: &Choice, media: &[u64], person: Option<u64>) -> laravel::Result<Preview> {
    let choice = choice.clone().tidied();
    let limited = policy::settings(author)
        .await?
        .is_some_and(|settings| settings.limited_mode);
    let rule = choice.rule(limited);
    let crowd = Crowd::of(&rule, &Known::of(author).await?);
    let reach = audience::reach(author, &rule).await?;
    let rows = members(author, &crowd).await?;
    let (total, previous, next) = (rows.total(), rows.previous_page_url(), rows.next_page_url());
    let ids: Vec<u64> = rows.into_items().iter().map(|user| user.id).collect();
    let listed = shown(author, &ids, &choice.include_people).await?;

    let person = match person {
        Some(id)
            if choice.include_people.contains(&id)
                || choice.exclude_people.contains(&id)
                || friends::are_friends(author, id).await? =>
        {
            match friends::summary(author, id).await? {
                Some(summary) => {
                    let (allowed, reason) = audience::explain(author, &choice, id).await?;
                    Some(Person {
                        person: summary,
                        allowed,
                        reason,
                    })
                }
                None => None,
            }
        }
        _ => None,
    };

    Ok(Preview {
        empty: choice.audience != Audience::OnlyMe && reach.members == 0 && !reach.signed_out,
        reach,
        people: friends::summaries(author, &listed).await?,
        hidden: (ids.len() - listed.len()) as u64,
        total,
        previous,
        next,
        person,
        fingerprint: audience::fingerprint(author, &choice, media).await?,
    })
}

/// Whether a signed-out visitor would get a post with this choice.
pub fn guest(choice: &Choice, limited: bool) -> (bool, Reason) {
    let decision = decide(&choice.rule(limited), &Relation::guest());

    (decision.allowed, decision.reason)
}
