//! The rules screen. Every rule is the signed-in reader's own; another's number is not found.

use laravel::inertia::{self, Page, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::session::Session;
use laravel::validation::InvalidInput;
use serde::Serialize;
use serde_json::{Value, json};

use super::feed::RULES_OFF;
use crate::domain::feed::rules::{self, Draft, Refused};
use crate::domain::feed::scope::Scope;
use crate::domain::feed::window::Filters;
use crate::domain::feed::{Tab, window};
use crate::domain::friends::{self, PersonSummary};
use crate::models::{FeedRule, Post, User};

/// The skipped posts the screen lists.
const SKIPPED: usize = 10;

#[laravel::query]
pub struct Asked {
    /// One skipped post to look at this once.
    show: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: u64,
    kind: String,
    value: String,
    action: String,
    field: String,
    case_sensitive: bool,
    whole_word: bool,
    include_quotes: bool,
    except_author: Option<u64>,
    except_name: Option<String>,
    until: Option<String>,
    /// Its last day has passed.
    ended: bool,
    paused_tabs: Vec<String>,
    enabled: bool,
}

/// A post the rules keep out of the common feed. Its words are not sent: they are what the
/// reader chose not to see.
#[derive(Serialize)]
struct Skipped {
    id: String,
    author: PersonSummary,
    rule: u64,
}

async fn rows(reader: u64, stored: &[FeedRule]) -> laravel::Result<Vec<Row>> {
    let today = rules::today(reader).await?;
    // An author who closed their card since is left unnamed.
    let names = rules::known_authors(reader).await?;

    Ok(stored
        .iter()
        .map(|rule| Row {
            id: rule.id,
            kind: rule.kind.clone(),
            value: rule.value.clone(),
            action: rule.action.clone(),
            field: rule.field.clone(),
            case_sensitive: rule.case_sensitive,
            whole_word: rule.whole_word,
            include_quotes: rule.include_quotes,
            except_author: rule.except_author_id,
            except_name: rule
                .except_author_id
                .and_then(|id| names.iter().find(|person| person.id == id))
                .map(|person| person.name.clone()),
            until: rule.active_until.map(|day| day.to_string()),
            ended: rule.active_until.is_some_and(|day| day < today),
            paused_tabs: serde_json::from_str(&rule.paused_tabs).unwrap_or_default(),
            enabled: rule.enabled,
        })
        .collect())
}

async fn skipped(scope: &Scope) -> laravel::Result<(u64, Vec<Skipped>)> {
    let (count, _) = window::skipped(scope, Tab::All, &Filters::default()).await?;
    let (Some(held), Some(verdicts)) = (window::skipped_from(scope, Tab::All), &scope.verdicts) else {
        return Ok((0, Vec::new()));
    };
    let posts = Post::query()
        .filter(held)
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
        .limit(SKIPPED as u64)
        .get()
        .await?;
    let rules = verdicts
        .reasons(Tab::All, &posts.iter().map(|post| post.id).collect::<Vec<_>>())
        .await?;
    let mut found = Vec::new();
    for post in posts.iter() {
        if let Some(rule) = rules.get(&post.id).copied()
            && let Some(author) = friends::summary(scope.viewer, post.author_id).await?
        {
            found.push(Skipped {
                id: post.public_id.clone(),
                author,
                rule,
            });
        }
    }

    Ok((count, found))
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Query(asked): Query<Asked>,
) -> laravel::Result<Page> {
    let reader = user.id;
    let stored = rules::stored(reader).await?;
    // What the rules would hide is listed even while they are set aside.
    let scope = Scope::of(reader).await?;
    let (count, list) = skipped(&scope).await?;
    let shown = match asked.show.as_deref() {
        Some(id) => Some(json!({ "post": window::linked(reader, id).await? })),
        None => None,
    };
    let active: Vec<rules::Rule> = stored
        .iter()
        .filter(|rule| rule.enabled)
        .map(rules::Rule::from)
        .collect();

    Ok(inertia::render(
        "Feed/Rules",
        props! {
            "rules" => rows(reader, &stored).await?,
            "conflicts" => rules::conflicts(&active),
            "merges" => rules::mergeable(&stored),
            "skipped" => json!({ "count": count, "posts": list }),
            "shown" => shown,
            "off" => session.get::<bool>(RULES_OFF).unwrap_or(false),
            "authors" => rules::known_authors(reader).await?,
            "tabs" => Tab::EVERY,
            "gallerySizes" => rules::GALLERY_OVER,
            "today" => rules::today(reader).await?.to_string(),
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Form {
    kind: String,
    #[serde(default)]
    value: String,
    action: String,
    #[serde(default)]
    field: String,
    #[serde(default)]
    case_sensitive: bool,
    #[serde(default)]
    whole_word: bool,
    #[serde(default)]
    include_quotes: bool,
    #[serde(default)]
    except_author: Option<u64>,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    paused_tabs: Vec<String>,
    #[serde(default)]
    enabled: bool,
}

impl From<Form> for Draft {
    fn from(form: Form) -> Self {
        Self {
            kind: form.kind,
            value: form.value,
            action: form.action,
            field: form.field,
            case_sensitive: form.case_sensitive,
            whole_word: form.whole_word,
            include_quotes: form.include_quotes,
            except_author: form.except_author,
            until: form.until.unwrap_or_default(),
            paused_tabs: form.paused_tabs,
            enabled: form.enabled,
        }
    }
}

fn invalid(field: &str, message: String) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, message);
    errors.into()
}

fn refused(why: Refused) -> laravel::Error {
    let (field, message) = match why {
        Refused::Kind => ("kind", lang::get!("feed.rule_kind_unknown")),
        Refused::Value => ("value", lang::get!("feed.rule_value_invalid")),
        Refused::Action => ("action", lang::get!("feed.unknown_setting")),
        Refused::Field => ("field", lang::get!("feed.unknown_setting")),
        Refused::Author => ("except_author", lang::get!("feed.unknown_source")),
        Refused::Until => ("until", lang::get!("feed.rule_until_past")),
        Refused::Tab => ("paused_tabs", lang::get!("feed.unknown_tab")),
        Refused::TooMany => ("value", lang::get!("feed.rule_too_many", count = rules::MAX_RULES)),
    };

    invalid(field, message)
}

pub async fn store(Authenticated(user): Authenticated<User>, Valid(form): Valid<Form>) -> laravel::Result<Redirect> {
    rules::add(user.id, form.into()).await?.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.rule_saved")))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(id): Params<u64>,
    Valid(form): Valid<Form>,
) -> laravel::Result<Redirect> {
    let Some(done) = rules::change(user.id, id, form.into()).await? else {
        laravel::abort!(404);
    };
    done.map_err(refused)?;

    Ok(Redirect::back().with("status", lang::get!("flash.rule_saved")))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    if !rules::remove(user.id, id).await? {
        laravel::abort!(404);
    }

    Ok(Redirect::back().with("status", lang::get!("flash.rule_removed")))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Listed {
    #[serde(default)]
    rules: Vec<u64>,
}

pub async fn order(Authenticated(user): Authenticated<User>, Valid(form): Valid<Listed>) -> laravel::Result<Redirect> {
    if !rules::reorder(user.id, &form.rules).await? {
        return Err(invalid("rules", lang::get!("feed.rules_changed")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.rules_ordered")))
}

pub async fn merge(Authenticated(user): Authenticated<User>, Valid(form): Valid<Listed>) -> laravel::Result<Redirect> {
    if !rules::merge(user.id, &form.rules).await? {
        return Err(invalid("rules", lang::get!("feed.rules_changed")));
    }

    Ok(Redirect::back().with("status", lang::get!("flash.rules_merged")))
}

/// What a rule would hide of the recent feed. Nothing is saved.
pub async fn preview(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Form>,
) -> laravel::Result<Json<Value>> {
    let trial = rules::try_out(user.id, form.into()).await?.map_err(refused)?;

    Ok(Json(json!(trial)))
}

/// Sets the rules aside until the reader says otherwise or the session ends.
pub async fn set_aside(Authenticated(_): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    session.put(RULES_OFF, true);

    Ok(Redirect::back().with("status", lang::get!("flash.rules_off")))
}

pub async fn restore(Authenticated(_): Authenticated<User>, session: Session) -> laravel::Result<Redirect> {
    session.forget(RULES_OFF);

    Ok(Redirect::back().with("status", lang::get!("flash.rules_on")))
}
