//! One finished change of address for every demo account. No mail and no job is made.

use laravel::model::create;
use laravel::str;
use laravel::time::ToSpan;

use crate::models::{AccountChange, ChangeStage, User};

pub async fn demo(user: &User, number: usize) -> laravel::Result<()> {
    if AccountChange::first_where(AccountChange::user_id.eq(user.id))
        .await?
        .is_some()
    {
        return Ok(());
    }
    let then = laravel::now().timestamp() - (90 * 24).hours();
    create!(AccountChange {
        public_id: str::random(32),
        user_id: user.id,
        kind: "email",
        stage: ChangeStage::Completed.as_str(),
        old_value: format!("user{number}.old@example.org"),
        new_value: user.email.clone(),
        code_version: 2_i64,
        code_sent_at: then,
        sent_version: Some(2_i64),
        expires_at: then + 24.hours(),
        old_confirmed_at: Some(then),
        completed_at: Some(then),
        revert_until: Some(then + (7 * 24).hours()),
    })
    .await?;

    Ok(())
}
