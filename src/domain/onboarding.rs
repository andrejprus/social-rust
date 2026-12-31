//! The questionnaire after the first login: one draft per account, saved step by step and
//! turned into the profile at the end.

use laravel::db;
use laravel::model::{create, update};

use crate::config::onboarding::OnboardingConfig;
use crate::domain::discovery::index;
use crate::domain::handles;
use crate::domain::names;
use crate::domain::privacy::Relation;
use crate::domain::privacy::profile::ProfileRules;
use crate::domain::profiles;
use crate::domain::registration::has_visible_content as has_visible_character;
use crate::domain::welcome;
use crate::models::{AccountStatus, Audience, Profile, ProfileDraft, Step, User, UserInterest};

pub const NAME_LENGTH: usize = 100;
pub const HANDLE_LENGTH: usize = handles::MAX_LENGTH;
pub const BIO_LENGTH: usize = 500;
pub const GENDERS: [&str; 3] = ["female", "male", "custom"];

/// Invalid fields with their messages.
pub type Problems = Vec<(&'static str, String)>;

/// What a request may change. Absent fields stay as they are.
#[derive(Default)]
pub struct Changes {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub handle: Option<String>,
    pub bio: Option<String>,
    /// Empty says nothing about it.
    pub gender: Option<String>,
    pub card_audience: Option<Audience>,
    pub bio_audience: Option<Audience>,
    pub birth_date_audience: Option<Audience>,
    pub gender_audience: Option<Audience>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Saved,
    /// The draft changed since the page was read.
    Stale,
    /// The questionnaire is already finished.
    Closed,
    Invalid(Problems),
}

/// The only draft of `user`, started on first use.
pub async fn draft(user: u64) -> laravel::Result<ProfileDraft> {
    if let Some(draft) = find(user).await? {
        return Ok(draft);
    }
    let created = create!(ProfileDraft {
        user_id: user,
        version: 1,
        card_audience: Audience::Members.as_str(),
        bio_audience: Audience::Members.as_str(),
        birth_date_audience: Audience::OnlyMe.as_str(),
        gender_audience: Audience::OnlyMe.as_str(),
    })
    .await;

    match created {
        Err(error) if db::is_unique_violation(&error) => {
            ProfileDraft::query()
                .filter(ProfileDraft::user_id.eq(user))
                .first_or_fail()
                .await
        }
        other => other,
    }
}

async fn find(user: u64) -> laravel::Result<Option<ProfileDraft>> {
    ProfileDraft::first_where(ProfileDraft::user_id.eq(user)).await
}

/// The names as they will be stored: the draft's, else those given at registration.
pub fn names<'a>(user: &'a User, draft: &'a ProfileDraft) -> (&'a str, &'a str) {
    (
        draft.first_name.as_deref().unwrap_or(&user.first_name),
        draft.last_name.as_deref().unwrap_or(&user.last_name),
    )
}

/// The required items and whether each one is filled in.
pub async fn required_items(user: &User, draft: &ProfileDraft) -> laravel::Result<[(&'static str, bool); 3]> {
    let (first, _) = names(user, draft);

    let handle = match &draft.handle {
        Some(handle) => check_handle(handle, user.id).await?.is_ok(),
        None => false,
    };

    Ok([
        ("first_name", has_visible_character(first)),
        ("handle", handle),
        ("privacy", draft.privacy_reviewed_at.is_some()),
    ])
}

/// The furthest step that may be opened: nothing behind an unfinished required step.
pub async fn furthest_step(user: &User, draft: &ProfileDraft) -> laravel::Result<Step> {
    let [first, handle, privacy] = required_items(user, draft).await?.map(|(_, done)| done);

    Ok(if !(first && handle) {
        Step::Basics
    } else if !privacy {
        Step::Privacy
    } else {
        Step::Summary
    })
}

pub async fn current_step(user: &User, draft: &ProfileDraft) -> laravel::Result<Step> {
    let furthest = furthest_step(user, draft).await?;

    Ok(draft.step.unwrap_or_default().min(furthest))
}

/// The spelling to store, or the message that says why the handle cannot be used.
async fn check_handle(typed: &str, user: u64) -> laravel::Result<Result<String, String>> {
    Ok(handles::check(typed, user)
        .await?
        .map(|handle| handle.display)
        .map_err(|rejection| rejection.message()))
}

/// Limits that hold even for a half-typed draft.
fn too_long(changes: &Changes) -> Problems {
    [
        ("first_name", &changes.first_name, NAME_LENGTH),
        ("last_name", &changes.last_name, NAME_LENGTH),
        ("handle", &changes.handle, HANDLE_LENGTH),
        ("bio", &changes.bio, BIO_LENGTH),
    ]
    .into_iter()
    .filter(|(_, value, max)| value.as_ref().is_some_and(|value| value.chars().count() > *max))
    .map(|(field, _, max)| (field, laravel::lang::get!("validation_rule.too_long", max = max)))
    .collect()
}

/// What keeps `step` from being left forwards.
async fn step_problems(user: &User, draft: &ProfileDraft, step: Step) -> laravel::Result<Problems> {
    let mut problems = Problems::new();
    if step == Step::Basics {
        // One name is enough; a surname may be added.
        if !has_visible_character(names(user, draft).0) {
            problems.push(("first_name", laravel::lang::get!("validation_rule.required_field")));
        }
        let typed = draft.handle.as_deref().unwrap_or_default();
        if let Err(problem) = check_handle(typed, user.id).await? {
            problems.push(("handle", problem));
        }
    }

    Ok(problems)
}

fn apply(draft: &mut ProfileDraft, changes: Changes) {
    if let Some(value) = changes.first_name {
        draft.first_name = Some(names::clean(&value));
    }
    if let Some(value) = changes.last_name {
        draft.last_name = Some(names::clean(&value));
    }
    if let Some(value) = changes.handle {
        draft.handle = Some(value.trim().to_owned()).filter(|handle| !handle.is_empty());
    }
    if let Some(value) = changes.bio {
        draft.bio = Some(value).filter(|bio| !bio.trim().is_empty());
    }
    if let Some(value) = changes.gender {
        draft.gender = Some(if GENDERS.contains(&value.as_str()) {
            value
        } else {
            String::new()
        });
    }
    if let Some(value) = changes.card_audience {
        draft.card_audience = value.as_str().to_owned();
    }
    if let Some(value) = changes.bio_audience {
        draft.bio_audience = value.as_str().to_owned();
    }
    if let Some(value) = changes.birth_date_audience {
        draft.birth_date_audience = value.as_str().to_owned();
    }
    if let Some(value) = changes.gender_audience {
        draft.gender_audience = value.as_str().to_owned();
    }
}

pub enum Move {
    /// Store what was typed and stay.
    Autosave,
    /// To the following step, or to the one named.
    To(Option<Step>),
}

/// Saves the fields of `step` unless the draft changed since `version` was read. Going
/// forward checks the step; going back or autosaving keeps even unfinished input.
pub async fn save(user: &User, step: Step, version: i64, changes: Changes, movement: Move) -> laravel::Result<Outcome> {
    if profiles::find(user.id).await?.is_some() {
        return Ok(Outcome::Closed);
    }
    let mut draft = draft(user.id).await?;
    if draft.completed_at.is_some() {
        return Ok(Outcome::Closed);
    }
    if draft.version != version {
        return Ok(Outcome::Stale);
    }
    let problems = too_long(&changes);
    if !problems.is_empty() {
        return Ok(Outcome::Invalid(problems));
    }
    // A step behind an unfinished required one cannot be written to either.
    if step > furthest_step(user, &draft).await? {
        return Ok(skipped());
    }
    let typed_handle = changes.handle.is_some();
    apply(&mut draft, changes);
    if let Some(handle) = draft.handle.as_deref().filter(|_| typed_handle)
        && let Ok(stored) = check_handle(handle, user.id).await?
    {
        draft.handle = Some(stored);
    }

    if let Move::To(to) = movement {
        let to = to.unwrap_or(match step {
            Step::Basics => Step::About,
            Step::About => Step::Privacy,
            Step::Privacy | Step::Summary => Step::Summary,
        });
        if to > step {
            let problems = step_problems(user, &draft, step).await?;
            if !problems.is_empty() {
                return Ok(Outcome::Invalid(problems));
            }
            if step == Step::Privacy {
                draft.privacy_reviewed_at = Some(laravel::now().timestamp());
            }
            if to > furthest_step(user, &draft).await? {
                return Ok(skipped());
            }
        }
        draft.step = Some(to);
    }

    let changed = ProfileDraft::query()
        .filter(ProfileDraft::id.eq(draft.id))
        .filter(ProfileDraft::version.eq(version))
        .filter(ProfileDraft::completed_at.is_null())
        .update()
        .version(version + 1)
        .step(draft.step)
        .first_name(draft.first_name)
        .last_name(draft.last_name)
        .handle(draft.handle)
        .bio(draft.bio)
        .gender(draft.gender)
        .card_audience(draft.card_audience)
        .bio_audience(draft.bio_audience)
        .birth_date_audience(draft.birth_date_audience)
        .gender_audience(draft.gender_audience)
        .privacy_reviewed_at(draft.privacy_reviewed_at)
        .await?;

    Ok(if changed == 1 { Outcome::Saved } else { Outcome::Stale })
}

fn skipped() -> Outcome {
    Outcome::Invalid(vec![("step", laravel::lang::get!("onboarding.step_locked"))])
}

/// Turns the draft, exactly as confirmed at `version`, into the profile. Safe to repeat.
pub async fn finish(mut user: User, version: i64) -> laravel::Result<Outcome> {
    if profiles::find(user.id).await?.is_some() {
        return Ok(Outcome::Closed);
    }
    let draft = draft(user.id).await?;
    if draft.completed_at.is_some() {
        return Ok(Outcome::Closed);
    }
    if draft.version != version {
        return Ok(Outcome::Stale);
    }
    let mut problems = step_problems(&user, &draft, Step::Basics).await?;
    if draft.privacy_reviewed_at.is_none() {
        problems.push(("step", laravel::lang::get!("onboarding.step_locked")));
    }
    let handle = draft.handle.clone().unwrap_or_default();
    if !problems.is_empty() {
        return Ok(Outcome::Invalid(problems));
    }
    let (first, last) = names(&user, &draft);
    let (first, last) = (first.to_owned(), last.to_owned());

    let finished = db::transaction(async |_| {
        // Checked again here: the handle may have been taken or reserved meanwhile.
        if let Err(problem) = check_handle(&handle, user.id).await? {
            return Ok(Outcome::Invalid(vec![("handle", problem)]));
        }
        // Claiming the confirmed version first makes one of competing requests win.
        let claimed = ProfileDraft::query()
            .filter(ProfileDraft::id.eq(draft.id))
            .filter(ProfileDraft::version.eq(version))
            .filter(ProfileDraft::completed_at.is_null())
            .update()
            .version(version + 1)
            .completed_at(Some(laravel::now().timestamp()))
            .await?;
        if claimed != 1 {
            let completed = find(user.id).await?.is_some_and(|draft| draft.completed_at.is_some());
            return Ok(if completed { Outcome::Closed } else { Outcome::Stale });
        }
        create!(Profile {
            user_id: user.id,
            // The lowercase key is unique; the typed spelling is what people see.
            handle: handle.to_ascii_lowercase(),
            handle_display: Some(handle.clone()),
            bio: draft.bio.clone(),
            card_audience: kept(&draft.card_audience),
            bio_audience: kept(&draft.bio_audience),
            birth_date_audience: kept(&draft.birth_date_audience),
            gender_audience: kept(&draft.gender_audience),
        })
        .await?;
        update!(user {
            first_name: first.clone(),
            last_name: last.clone(),
            name: User::full_name(&first, &last),
            status: AccountStatus::Active,
        })
        .await?;
        index::refresh(user.id).await?;
        welcome::start(user.id).await?;

        Ok(Outcome::Saved)
    })
    .await;

    match finished {
        // Another request finished, or somebody took the handle meanwhile.
        Err(error) if db::is_unique_violation(&error) => Ok(match profiles::find(user.id).await? {
            Some(_) => Outcome::Closed,
            None => Outcome::Invalid(vec![("handle", laravel::lang::get!("validation_rule.handle_taken"))]),
        }),
        other => other,
    }
}

/// The interests offered, in configured order.
pub fn offered_interests() -> Vec<String> {
    laravel::config().section::<OnboardingConfig>().interests.clone()
}

/// Whether `user` just finished and has not yet seen the interest selection.
pub async fn awaits_interests(user: u64) -> laravel::Result<bool> {
    Ok(find(user)
        .await?
        .is_some_and(|draft| draft.completed_at.is_some() && draft.interests_chosen_at.is_none()))
}

/// Stores the starting interests once; an empty choice skips them.
pub async fn choose_interests(user: u64, mut chosen: Vec<String>) -> laravel::Result<Outcome> {
    let offered = offered_interests();
    if chosen.iter().any(|interest| !offered.contains(interest)) {
        return Ok(Outcome::Invalid(vec![(
            "interests",
            laravel::lang::get!("validation_rule.unknown_interest"),
        )]));
    }
    chosen.sort();
    chosen.dedup();

    db::transaction(async |_| {
        let claimed = ProfileDraft::query()
            .filter(ProfileDraft::user_id.eq(user))
            .filter(ProfileDraft::completed_at.is_not_null())
            .filter(ProfileDraft::interests_chosen_at.is_null())
            .update()
            .interests_chosen_at(Some(laravel::now().timestamp()))
            .await?;
        if claimed != 1 {
            return Ok(Outcome::Closed);
        }
        for interest in &chosen {
            create!(UserInterest {
                user_id: user,
                interest: interest,
            })
            .await?;
        }

        Ok(Outcome::Saved)
    })
    .await
}

/// What the profile takes over from the draft: a value nobody understands closes the part.
fn kept(stored: &str) -> &'static str {
    Audience::parse(stored).unwrap_or(Audience::OnlyMe).as_str()
}

/// What others will see once the draft is the profile.
pub fn preview(user: &User, draft: &ProfileDraft, relation: &Relation) -> Option<profiles::PublicCard> {
    let (first, last) = names(user, draft);
    let mut shown = user.clone();
    shown.name = User::full_name(first, last);
    let rules = ProfileRules::new([
        &draft.card_audience,
        &draft.bio_audience,
        &draft.birth_date_audience,
        &draft.gender_audience,
    ]);

    profiles::card_of(
        &shown,
        draft.handle.as_deref().unwrap_or_default(),
        draft.bio.as_deref(),
        &rules,
        relation,
    )
}
