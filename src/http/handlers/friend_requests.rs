//! Sending friend requests and answering them.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::validation::InvalidInput;
use serde_json::{Value, json};

use crate::domain::circles;
use crate::domain::email_verification::ensure_can_publish;
use crate::domain::friends::requests::{self, Answer, Filters, NoLinks, Sent, Snooze, Tab};
use crate::domain::registration::VisibleText;
use crate::models::User;

/// What to show of the list. Anything typed into the address is taken as it is, and a value
/// nobody offers matches nothing; an unknown tab is the incoming one.
#[laravel::query]
pub struct Chosen {
    tab: Option<String>,
    from: Option<String>,
    to: Option<String>,
    mutual: Option<String>,
    circle: Option<String>,
    zone: Option<String>,
}

impl Chosen {
    fn parts(self) -> (Tab, Filters) {
        let tab = match self.tab.as_deref() {
            Some("outgoing") => Tab::Outgoing,
            Some("later") => Tab::Later,
            _ => Tab::Incoming,
        };
        let filters = Filters {
            from: self.from.unwrap_or_default(),
            to: self.to.unwrap_or_default(),
            mutual: self.mutual.unwrap_or_default(),
            circle: self.circle.unwrap_or_default(),
            zone: self.zone.unwrap_or_default(),
        };

        (tab, filters)
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreRequest {
    user: u64,
    #[validate(max_length(200), VisibleText, NoLinks, label = "attribute.intro")]
    intro: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Refusal {
    /// Also stop this person from asking again.
    #[serde(default)]
    forbid: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Postpone {
    #[validate(required, label = "attribute.until")]
    until: Option<Date>,
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(chosen): Query<Chosen>) -> laravel::Result<Page> {
    let (tab, filters) = chosen.parts();
    let list = requests::list(user.id, tab, &filters).await?;
    let all = Filters::default();

    Ok(inertia::render(
        "Friends/Requests",
        props! {
            "tab" => tab,
            "requests" => list,
            "filters" => filters,
            "counts" => json!({
                "incoming": requests::cached_count(user.id, Tab::Incoming, &all).await?,
                "later": requests::cached_count(user.id, Tab::Later, &all).await?,
                "outgoing": requests::cached_count(user.id, Tab::Outgoing, &all).await?,
            }),
            "today" => requests::today(),
            "circles" => circles::choices(user.id).await?,
            "pinned" => circles::pinned(user.id).await?,
        },
    ))
}

/// Asked by the filter panel before the filters are applied.
pub async fn count(
    Authenticated(user): Authenticated<User>,
    Query(chosen): Query<Chosen>,
) -> laravel::Result<Json<Value>> {
    let (tab, filters) = chosen.parts();

    Ok(Json(
        json!({ "count": requests::cached_count(user.id, tab, &filters).await? }),
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<StoreRequest>,
) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;
    let refused = |message| Err(invalid("request", message));

    match requests::send(&user, form.user, form.intro).await? {
        // Sent twice ends the same as sent once.
        Sent::Sent | Sent::AlreadyAsked => Ok(Redirect::back().with("status", lang::get!("flash.request_sent"))),
        Sent::TheyAsked => Ok(Redirect::back().with("status", lang::get!("requests.they_asked"))),
        Sent::AlreadyFriends => Ok(Redirect::back().with("status", lang::get!("requests.already_friends"))),
        Sent::NotFound => laravel::abort!(404),
        Sent::Yourself => refused(lang::get!("requests.yourself")),
        Sent::Unavailable => refused(lang::get!("requests.unavailable")),
        Sent::TooManyPending => refused(lang::get!("requests.too_many")),
        Sent::TooFast => refused(lang::get!("requests.too_fast")),
    }
}

fn answered(answer: Answer, done: String) -> laravel::Result<Redirect> {
    match answer {
        Answer::Done => Ok(Redirect::back().with("status", done)),
        Answer::NotFound => laravel::abort!(404),
        Answer::Gone => Err(invalid("request", lang::get!("requests.gone"))),
    }
}

pub async fn accept(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    ensure_can_publish(&user)?;

    answered(requests::accept(&user, id).await?, lang::get!("flash.request_accepted"))
}

pub async fn refuse(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Refusal>,
) -> laravel::Result<Redirect> {
    answered(
        requests::decline(user.id, id, form.forbid).await?,
        lang::get!("flash.request_declined"),
    )
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    answered(
        requests::cancel(user.id, id).await?,
        lang::get!("flash.request_cancelled"),
    )
}

async fn postpone(user: u64, id: u64, until: Option<Date>, done: String) -> laravel::Result<Redirect> {
    match requests::snooze(user, id, until).await? {
        Snooze::Done => Ok(Redirect::back().with("status", done)),
        Snooze::NotFound => laravel::abort!(404),
        Snooze::BadDate => Err(invalid("until", lang::get!("requests.bad_date"))),
    }
}

pub async fn snooze(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Postpone>,
) -> laravel::Result<Redirect> {
    postpone(user.id, id, form.until, lang::get!("flash.request_postponed")).await
}

pub async fn unsnooze(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    postpone(user.id, id, None, lang::get!("flash.request_returned")).await
}
