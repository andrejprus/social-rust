use laravel::db::seeder;
use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::models::{HandleHold, LinkCard, LinkStatus, User};

const FROZEN: &str = "frozen@example.com";
const UNREACHABLE: &str = "state-unreachable-card";

/// Refusals the demo accounts never meet: a frozen account, a handle that is still kept back and
/// one that is free again, and a link whose site could not be reached. Its password is random.
#[seeder]
pub async fn module_states() -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let until = Some(now + 30.hours() * 24);
    match User::first_where(User::email.eq(FROZEN)).await? {
        Some(mut user) => {
            update!(user { frozen_until: until }).await?;
        }
        None => {
            let password = laravel::str::random(40);
            User::factory()
                .state(move |user, _| {
                    user.email(FROZEN.to_owned())
                        .password(password.clone())
                        .frozen_until(until)
                })
                .create()
                .await?;
        }
    }

    for (handle, days) in [("kept_back_handle", 180), ("free_again_handle", -1)] {
        let reserved_until = now + (days * 24_i64).hours();
        match HandleHold::first_where(HandleHold::handle.eq(handle)).await? {
            Some(mut hold) => {
                update!(hold {
                    reserved_until: reserved_until
                })
                .await?;
            }
            None => {
                create!(HandleHold {
                    handle: handle,
                    reserved_until: reserved_until,
                })
                .await?;
            }
        }
    }

    if LinkCard::first_where(LinkCard::url_key.eq(UNREACHABLE))
        .await?
        .is_none()
    {
        create!(LinkCard {
            url_key: UNREACHABLE,
            url: "https://example.com/unreachable",
            domain: "example.com",
            status: LinkStatus::Failed,
        })
        .await?;
    }

    Ok(())
}
