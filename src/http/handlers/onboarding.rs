use laravel::inertia::{self, props};
use laravel::lang;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, Rule, Rules};

use crate::domain::friends::{self, requests};
use crate::domain::invitations;
use crate::domain::navigation;
use crate::domain::onboarding::{self, Changes, Move, Outcome};
use crate::domain::posts::life;
use crate::domain::privacy::Relation;
use crate::domain::privacy::policy;
use crate::domain::profiles::{self, Seen};
use crate::domain::registration::VisibleText;
use crate::domain::welcome;
use crate::http::handlers::{blocks, feed, handle};
use crate::models::{OfferedAudience, Step, User};

/// The current step, or the interest selection right after finishing.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if profiles::find(user.id).await?.is_some() {
        if !onboarding::awaits_interests(user.id).await? {
            return Ok(onward(user.id).await?.into_response());
        }
        return Ok(
            inertia::render("Onboarding", props! { "interests" => onboarding::offered_interests() }).into_response(),
        );
    }
    let draft = onboarding::draft(user.id).await?;
    let (first_name, last_name) = onboarding::names(&user, &draft);
    let required = onboarding::required_items(&user, &draft).await?;
    let step = onboarding::current_step(&user, &draft).await?;

    Ok(inertia::render(
        "Onboarding",
        props! {
            "draft" => serde_json::json!({
                "version": draft.version,
                "step": step,
                "savedAt": draft.updated_at,
                "requiredDone": required.iter().filter(|(_, done)| *done).count(),
                "requiredTotal": required.len(),
                "fields": {
                    "first_name": first_name,
                    "last_name": last_name,
                    "handle": draft.handle.as_deref().unwrap_or_default(),
                    "bio": draft.bio.as_deref().unwrap_or_default(),
                    "gender": draft.gender.as_deref().or(user.gender.as_deref()).unwrap_or_default(),
                    "card_audience": OfferedAudience::shown(&draft.card_audience),
                    "bio_audience": OfferedAudience::shown(&draft.bio_audience),
                    "birth_date_audience": OfferedAudience::shown(&draft.birth_date_audience),
                    "gender_audience": OfferedAudience::shown(&draft.gender_audience),
                },
            }),
            "registration" => serde_json::json!({
                "email": user.email,
                "birthDate": user.birth_date.map(|date| date.to_string()),
            }),
            "preview" => serde_json::json!({
                "guest": onboarding::preview(&user, &draft, &Relation::guest()),
                "member": onboarding::preview(&user, &draft, &Relation::any_member()),
                "friend": onboarding::preview(&user, &draft, &Relation::any_friend()),
            }),
        },
    )
    .into_response())
}

#[laravel::input]
#[validate(authenticated, rules = Self::live)]
pub struct Draft {
    #[validate(required)]
    version: i64,
    #[serde(default)]
    autosave: bool,
    to: Option<Step>,
    first_name: Option<String>,
    last_name: Option<String>,
    handle: Option<String>,
    bio: Option<String>,
    #[validate(one_of(["female", "male", "custom"]), label = "attribute.gender")]
    gender: Option<String>,
    card_audience: Option<OfferedAudience>,
    bio_audience: Option<OfferedAudience>,
    birth_date_audience: Option<OfferedAudience>,
    gender_audience: Option<OfferedAudience>,
}

impl Draft {
    /// A draft is stored however unfinished it is, so its fields are judged only when the
    /// person asks while typing; what leaving a step needs is checked by the domain.
    async fn live(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        if !request.is_precognitive() {
            return Ok(rules);
        }
        let name = || {
            [
                Rule::required(),
                Rule::max_length(onboarding::NAME_LENGTH),
                Rule::custom(VisibleText),
            ]
        };

        Ok(rules
            .field("first_name", name())
            .field(
                "last_name",
                [Rule::max_length(onboarding::NAME_LENGTH), Rule::custom(VisibleText)],
            )
            .field("bio", [Rule::max_length(onboarding::BIO_LENGTH)]))
    }
}

#[laravel::input]
#[validate(authenticated)]
pub struct Interests {
    #[serde(default)]
    interests: Vec<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(step): Params<String>,
    Valid(form): Valid<Draft>,
) -> laravel::Result<Redirect> {
    let step = match step.as_str() {
        "basics" => Step::Basics,
        "about" => Step::About,
        "privacy" => Step::Privacy,
        "summary" => Step::Summary,
        _ => laravel::abort!(404),
    };
    // A request carries every field of its step: an empty one arrives as absent.
    let changes = match step {
        Step::Basics => Changes {
            first_name: Some(form.first_name.unwrap_or_default()),
            last_name: Some(form.last_name.unwrap_or_default()),
            handle: Some(form.handle.unwrap_or_default()),
            ..Changes::default()
        },
        Step::About => Changes {
            bio: Some(form.bio.unwrap_or_default()),
            gender: Some(form.gender.unwrap_or_default()),
            ..Changes::default()
        },
        Step::Privacy => Changes {
            card_audience: form.card_audience.map(Into::into),
            bio_audience: form.bio_audience.map(Into::into),
            birth_date_audience: form.birth_date_audience.map(Into::into),
            gender_audience: form.gender_audience.map(Into::into),
            ..Changes::default()
        },
        Step::Summary => Changes::default(),
    };
    let movement = if form.autosave {
        Move::Autosave
    } else {
        Move::To(form.to)
    };

    respond(onboarding::save(&user, step, form.version, changes, movement).await?)
}

pub async fn interests(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<Interests>,
) -> laravel::Result<Redirect> {
    Ok(match onboarding::choose_interests(user.id, form.interests).await? {
        Outcome::Saved | Outcome::Closed => onward(user.id).await?,
        outcome => respond(outcome)?,
    })
}

#[laravel::input]
#[validate(authenticated)]
pub struct Finish {
    #[validate(required)]
    version: i64,
    #[serde(default)]
    confirmed: bool,
}

pub async fn finish(Authenticated(user): Authenticated<User>, Valid(form): Valid<Finish>) -> laravel::Result<Redirect> {
    if !form.confirmed {
        let message = lang::get!("onboarding.confirm_required");
        return respond(Outcome::Invalid(vec![("confirmed", message)]));
    }

    Ok(match onboarding::finish(user, form.version).await? {
        // The questionnaire page goes on to the interests, or to the feed.
        Outcome::Saved | Outcome::Closed => redirect!(show),
        outcome => respond(outcome)?,
    })
}

/// Where a member goes once the questionnaire is over: to the invitation they came with, else
/// into the introduction while it is on, else to the feed.
async fn onward(user: u64) -> laravel::Result<Redirect> {
    if invitations::claimed(user).await?.is_some() {
        return Ok(Redirect::to("/invitation"));
    }
    Ok(match welcome::find(user).await? {
        Some(row) if welcome::running(&row) => Redirect::to("/welcome"),
        _ => redirect!(feed::show),
    })
}

fn respond(outcome: Outcome) -> laravel::Result<Redirect> {
    let problems = match outcome {
        Outcome::Saved => return Ok(Redirect::back()),
        Outcome::Closed => return Ok(redirect!(show)),
        Outcome::Stale => vec![("version", lang::get!("onboarding.stale"))],
        Outcome::Invalid(problems) => problems,
    };
    let mut errors = InvalidInput::new();
    for (field, message) in problems {
        errors.add(field, message);
    }

    Err(errors.into())
}

/// Which page of the posts under a profile.
#[laravel::query]
pub struct WallPage {
    page: Option<u64>,
}

pub async fn card(
    auth: laravel::auth::Auth<User>,
    Params(address): Params<String>,
    Query(wall): Query<WallPage>,
) -> laravel::Result<Response> {
    let visitor = auth.user().await?.map(|user| user.id);
    let Some((seen, owner)) = profiles::seen_at(&address.to_lowercase(), visitor).await? else {
        return Ok(handle::former_address(&address, visitor).await?.into_response());
    };
    let card = match seen {
        Seen::Card(card) => card,
        Seen::Blocked { block_id, name } => return Ok(blocks::stub(block_id, name).into_response()),
        Seen::Nothing => laravel::abort!(404),
    };
    let own = visitor == Some(owner);
    // The way to the friend list, only where it would show something.
    let friends_on = navigation::enabled("friends");
    let friend_list = match visitor {
        Some(visitor) if friends_on => policy::may_see_friend_list(owner, Some(visitor)).await?,
        _ => false,
    };
    let follow_list = match visitor {
        Some(visitor) if friends_on => policy::may_see_follow_list(owner, Some(visitor)).await?,
        _ => false,
    };
    // Buttons for a member looking at somebody else.
    let relationship = match visitor {
        Some(visitor) if friends_on && !own && profiles::find(visitor).await?.is_some() => {
            Some(requests::relationship(visitor, owner).await?)
        }
        _ => None,
    };
    // Passing somebody's profile on is for them to allow.
    let shareable = own || friends::settings::of(owner).await?.contact_sharing;
    let closed = if own {
        profiles::closed_parts(owner).await?
    } else {
        Vec::new()
    };

    let posts = life::wall(owner, visitor, wall.page.unwrap_or(1) <= 1).await?;
    // The same care as on the address of a post itself.
    let (private, unlisted) = (posts.private, posts.unlisted);
    let mut response = inertia::render(
        "Profile",
        props! {
            "shareable" => shareable,
            "card" => card,
            "own" => own,
            "closed" => closed,
            "relationship" => relationship,
            "friendList" => friend_list,
            "followList" => follow_list,
            "wall" => posts,
        },
    )
    .into_response();
    if private {
        response = response.with_header("cache-control", "private, no-store");
    }
    if unlisted {
        response = response.with_header("x-robots-tag", "noindex");
    }

    Ok(response)
}
