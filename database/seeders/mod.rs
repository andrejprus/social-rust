//! Demo accounts for trying every screen: `user1@example.com` to `user10@example.com`,
//! all with the password `password`.
//!
//! Running it again brings the same accounts up to date and leaves other data alone.
//! It refuses to run in production, where a known password must never exist.

mod background;
mod blocking;
mod circles;
mod comments;
mod credentials;
mod feed;
mod follows;
mod friends;
mod insights;
mod invitations;
mod navigation;
mod notifications;
mod onboarding;
mod password_reset;
mod posts;
mod presence;
mod privacy;
mod reaction_sets;
mod reactions;
mod sessions;
mod states;
mod welcome;

pub use blocking::blocking_states;
pub use friends::friend_states;
pub use onboarding::questionnaire_states;
pub use password_reset::password_reset_states;
pub use posts::post_states;
pub use privacy::privacy_states;
pub use states::module_states;

use laravel::config::app::Environment;
use laravel::db;
use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::time::ToSpan;
use laravel::time::civil::Date;

use crate::domain::discovery::index;
use crate::domain::email_verification::{
    AccountEvent, EMAIL_VERIFIED, EmailVerification, VerificationAttempt, VerificationIssue, address_mark,
};
use crate::domain::registration;
use crate::models::{
    AccountStatus, Audience, ConsentRecord, HandleDispute, HandleHistory, LoginDevice, NameOrder, NewsletterRequest,
    Profile, SecurityNotice, User,
};

use Audience::{Everyone, Members, OnlyMe};

struct Demo {
    first_name: &'static str,
    last_name: &'static str,
    birth_date: &'static str,
    gender: &'static str,
    newsletter: bool,
    handle: &'static str,
    former_handle: &'static str,
    bio: &'static str,
    /// Who sees the card, the bio, the birth date and the gender.
    audiences: [Audience; 4],
}

macro_rules! demo {
    ($first:literal $last:literal, $born:literal, $gender:literal, $news:literal,
     $handle:literal was $former:literal, $audiences:expr, $bio:literal) => {
        Demo {
            first_name: $first,
            last_name: $last,
            birth_date: $born,
            gender: $gender,
            newsletter: $news,
            handle: $handle,
            former_handle: $former,
            bio: $bio,
            audiences: $audiences,
        }
    };
}

#[rustfmt::skip]
const DEMOS: [Demo; 10] = [
    demo!("Emma" "Carter", "1994-03-18", "female", true, "emma_carter" was "emma_c", [Everyone, Everyone, Members, Everyone],
        "Landscape photographer. I chase early light and strong coffee."),
    demo!("Liam" "Bennett", "1988-11-02", "male", false, "liam_bennett" was "liamb", [Everyone, Members, OnlyMe, Members],
        "Backend developer who bakes sourdough on weekends."),
    demo!("Olivia" "Hughes", "2001-07-25", "female", true, "olivia_hughes" was "liv_h", [Members, Members, Members, Members],
        "Architecture student, sketching every staircase I meet."),
    demo!("Noah" "Sullivan", "1979-01-09", "male", false, "noah_sullivan" was "noah_s", [Everyone, Everyone, OnlyMe, OnlyMe],
        "Trail runner and volunteer mountain guide."),
    demo!("Ava" "Morgan", "1996-12-30", "custom", true, "ava_morgan" was "ava_draws", [Everyone, Members, Everyone, Everyone],
        "Illustrator. Mostly birds, sometimes dragons."),
    demo!("Ethan" "Brooks", "1984-05-14", "male", true, "ethan_brooks" was "ebrooks", [Members, OnlyMe, OnlyMe, Members],
        "History teacher and amateur chess player."),
    demo!("Sophia" "Reed", "1991-09-06", "female", false, "sophia_reed" was "sophie_r", [Everyone, Members, Members, OnlyMe],
        "Nurse on night shifts, gardener by day."),
    demo!("Mason" "Price", "2006-02-28", "male", false, "mason_price" was "mason_plays", [Members, Members, OnlyMe, OnlyMe],
        "First year at university. Drums, skateboards, ramen."),
    demo!("Isabella" "Ward", "1969-08-21", "female", true, "isabella_ward" was "bella_ward", [Everyone, Everyone, Everyone, Everyone],
        "Retired pilot learning to sail."),
    demo!("Lucas" "Foster", "1999-04-11", "male", false, "lucas_foster" was "lucas_f", [OnlyMe, OnlyMe, OnlyMe, OnlyMe],
        "Keeps to himself: a private card to try the access rules."),
];

/// Fails in production, even when `db:seed --force` was given.
pub fn ensure_not_production(environment: &Environment) -> laravel::Result<()> {
    if environment.is_production() {
        return Err(std::io::Error::other("demo accounts must never be seeded in production").into());
    }

    Ok(())
}

/// Seed the demo accounts.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    for (number, demo) in (1_usize..).zip(&DEMOS) {
        // Each asks for the next one's handle, so the request is about a taken one.
        let disputed = DEMOS[number % DEMOS.len()].handle;
        db::transaction(async |_| seed(number, demo, disputed).await).await?;
    }
    // A second pass: these name another demo account, which must exist by now.
    db::transaction(async |_| privacy::demo(&DEMOS).await).await?;
    background::demo(&DEMOS).await?;
    db::transaction(async |_| friends::demo(&DEMOS).await).await?;
    db::transaction(async |_| circles::demo(&DEMOS).await).await?;
    db::transaction(async |_| follows::demo(&DEMOS).await).await?;
    blocking::demo(&DEMOS).await?;
    // Pictures are written to disk, so no transaction is held around them.
    posts::demo(&DEMOS).await?;
    comments::demo(&DEMOS).await?;
    reactions::demo(&DEMOS).await?;
    reaction_sets::demo(&DEMOS).await?;
    notifications::demo(&DEMOS).await?;
    insights::demo().await?;
    invitations::demo().await?;
    db::transaction(async |_| presence::demo().await).await?;
    db::transaction(async |_| welcome::demo().await).await?;
    // Last: what was read and where each one stopped point at posts.
    db::transaction(async |_| feed::demo(&DEMOS).await).await?;

    Ok(())
}

async fn seed(number: usize, demo: &Demo, disputed: &str) -> laravel::Result<()> {
    let email = &format!("user{number}@example.com");
    let birth_date: Date = demo.birth_date.parse()?;
    let name = User::full_name(demo.first_name, demo.last_name);
    if User::first_where(User::email.eq(email)).await?.is_none() {
        create!(User {
            first_name: demo.first_name,
            last_name: demo.last_name,
            name: &name,
            email: email,
            password: "password",
            status: AccountStatus::Active,
            newsletter: demo.newsletter,
        })
        .await?;
    }
    let Some(mut user) = User::first_where(User::email.eq(email)).await? else {
        return Ok(());
    };
    let verified_at = user.email_verified_at.unwrap_or_else(|| laravel::now().timestamp());
    update!(user {
        first_name: demo.first_name,
        last_name: demo.last_name,
        name: &name,
        email_verified_at: Some(verified_at),
        birth_date: Some(birth_date),
        gender: Some(demo.gender.to_owned()),
        status: AccountStatus::Active,
        newsletter: demo.newsletter,
        last_login_at: Some(user.last_login_at.unwrap_or(verified_at)),
        password_changed_at: Some(user.password_changed_at.unwrap_or(verified_at)),
    })
    .await?;
    seed_sign_in_history(user.id).await?;
    sessions::demo(user.id, number).await?;
    credentials::demo(&user, number).await?;
    seed_confirmed_address(user.id, email).await?;
    onboarding::completed(&user, demo.handle, demo.bio, demo.audiences, number).await?;
    navigation::demo(&user, number).await?;

    EmailVerification::first_or_create(
        EmailVerification::user_id.eq(user.id),
        create!(EmailVerification {
            user_id: user.id,
            email: email,
            nonce: laravel::str::random(40),
            attempts: 1_i64,
            provider_id: Some("seeded".to_owned()),
            state: Some("sent".to_owned()),
            locale: Some("en".to_owned()),
            sent_at: verified_at,
            delivered_at: verified_at,
            expires_at: verified_at,
            registered_at: verified_at,
            first_verified_at: verified_at,
        }),
    )
    .await?;

    seed_letter(&user).await?;

    let [card, bio, born, gender] = demo.audiences.map(Audience::as_str);
    match Profile::first_where(Profile::user_id.eq(user.id)).await? {
        Some(mut profile) => {
            update!(profile {
                handle: demo.handle,
                handle_display: Some(demo.handle.to_owned()),
                latin_name: Some(name.clone()),
                pronunciation: Some(name.to_uppercase()),
                name_order: Some(NameOrder::GivenFirst),
                bio: Some(demo.bio.to_owned()),
                card_audience: card,
                bio_audience: bio,
                birth_date_audience: born,
                gender_audience: gender,
            })
            .await?;
        }
        None => {
            create!(Profile {
                user_id: user.id,
                handle: demo.handle,
                handle_display: Some(demo.handle.to_owned()),
                latin_name: Some(name.clone()),
                pronunciation: Some(name.to_uppercase()),
                name_order: Some(NameOrder::GivenFirst),
                bio: Some(demo.bio.to_owned()),
                card_audience: card,
                bio_audience: bio,
                birth_date_audience: born,
                gender_audience: gender,
            })
            .await?;
        }
    }

    index::refresh(user.id).await?;

    let history = HandleHistory::query()
        .filter(HandleHistory::user_id.eq(user.id))
        .filter(HandleHistory::handle.eq(demo.former_handle));
    if history.first().await?.is_none() {
        create!(HandleHistory {
            user_id: user.id,
            handle: demo.former_handle,
            reserved_until: Some(laravel::now().timestamp() + (90 * 24).hours()),
            redirect_until: Some(laravel::now().timestamp() + (30 * 24).hours()),
        })
        .await?;
    }
    let dispute = HandleDispute::query().filter(HandleDispute::user_id.eq(user.id));
    if dispute.first().await?.is_none() {
        create!(HandleDispute {
            user_id: user.id,
            handle: disputed,
            brand: format!("{} Studio", demo.last_name),
            details: "Demo request: the studio has traded under this name for years.",
        })
        .await?;
    }
    registration::accept_terms(user.id).await?;
    let newsletter = ConsentRecord::query()
        .filter(ConsentRecord::user_id.eq(user.id))
        .filter(ConsentRecord::document.eq("newsletter"));
    if user.newsletter && newsletter.first().await?.is_none() {
        registration::record_newsletter(user.id).await?;
    }
    // The wish noted at sign-up: confirmed where news is on, taken back where it is not.
    if NewsletterRequest::first_where(NewsletterRequest::user_id.eq(user.id))
        .await?
        .is_none()
    {
        let now = laravel::now().timestamp();
        create!(NewsletterRequest {
            user_id: user.id,
            offer: "2026-12-31",
            source: "registration",
            requested_at: now,
            confirmed_at: user.newsletter.then_some(now),
            cancelled_at: (!user.newsletter).then_some(now),
        })
        .await?;
    }

    Ok(())
}

/// The record left behind by a confirmed address.
async fn seed_confirmed_address(user: u64, email: &str) -> laravel::Result<()> {
    if EmailVerification::first_where(EmailVerification::user_id.eq(user))
        .await?
        .is_none()
    {
        let now = laravel::now().timestamp();
        create!(EmailVerification {
            user_id: user,
            email: email,
            nonce: laravel::str::random(40),
            attempts: 1_i64,
            provider_id: Some("seeded".to_owned()),
            state: Some("sent".to_owned()),
            locale: Some("en".to_owned()),
            sent_at: now,
            delivered_at: now,
            expires_at: now,
            registered_at: now,
            first_verified_at: now,
        })
        .await?;
    }

    Ok(())
}

/// The letter that confirmed the address, with its delivery and the event it led to.
async fn seed_letter(user: &User) -> laravel::Result<()> {
    if VerificationIssue::first_where(VerificationIssue::user_id.eq(user.id))
        .await?
        .is_some()
    {
        return Ok(());
    }
    let at = user.email_verified_at.unwrap_or_else(|| laravel::now().timestamp());
    let issue = create!(VerificationIssue::factory() {
        user_id: user.id,
        email_version: user.email_version,
        email_mark: address_mark(&user.email_key)?,
        request_key: format!("registration:{}", user.id),
        requested_at: at,
        issued_at: at,
        expires_at: at + 1.hours(),
        delivered_at: at,
        used_at: at,
        locale: Some("en".to_owned()),
        provider_id: Some("seeded".to_owned()),
    })
    .await?;
    create!(VerificationAttempt {
        issue_id: issue.id,
        number: 1_i64,
        category: "accepted",
        code: Some(250),
        attempted_at: at,
        recorded_at: at,
    })
    .await?;
    let noted = AccountEvent::query()
        .filter(AccountEvent::user_id.eq(user.id))
        .filter(AccountEvent::email_version.eq(user.email_version));
    if noted.first().await?.is_none() {
        create!(AccountEvent {
            event_id: laravel::str::random(32),
            kind: EMAIL_VERIFIED,
            user_id: user.id,
            email_version: user.email_version,
            occurred_at: at,
            published_at: Some(at),
        })
        .await?;
    }

    Ok(())
}

/// One known browser and the notice about it.
async fn seed_sign_in_history(user: u64) -> laravel::Result<()> {
    const BROWSER: &str = "Demo browser";

    if LoginDevice::first_where(LoginDevice::user_id.eq(user)).await?.is_none() {
        create!(LoginDevice {
            user_id: user,
            device: laravel::str::random(40),
            user_agent: Some(BROWSER.to_owned()),
        })
        .await?;
    }
    if SecurityNotice::first_where(SecurityNotice::user_id.eq(user))
        .await?
        .is_none()
    {
        create!(SecurityNotice {
            user_id: user,
            kind: "new_device",
            user_agent: Some(BROWSER.to_owned()),
        })
        .await?;
    }

    Ok(())
}

/// One unconfirmed account for each state of the VerifyEmail screen. Their passwords are random.
#[seeder]
pub async fn verification_states() -> laravel::Result<()> {
    ensure_not_production(&laravel::config().app.env)?;

    let accounts = || create!(User::factory().unverified() { password: laravel::str::random(40) });

    // Nothing sent yet.
    accounts().await?;
    for factory in [
        VerificationIssue::factory(),
        VerificationIssue::factory().expired(),
        VerificationIssue::factory().failed(),
    ] {
        let user = accounts().await?;
        let (id, email, version, mark) = (
            user.id,
            user.email.clone(),
            user.email_version,
            address_mark(&user.email_key)?,
        );
        create!(EmailVerification::factory() {
            user_id: id,
            email: email.clone(),
        })
        .await?;
        factory
            .state(move |issue, _| issue.user_id(id).email_version(version).email_mark(mark.clone()))
            .create()
            .await?;
    }
    // Conflicting: the letter was made for an earlier address.
    let user = accounts().await?;
    create!(VerificationIssue::factory() {
        user_id: user.id,
        email_version: user.email_version,
        email_mark: address_mark("earlier@example.com")?,
    })
    .await?;
    create!(EmailVerification::factory() { user_id: user.id }).await?;

    Ok(())
}
