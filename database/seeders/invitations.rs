//! Invitations of every demo account in each state. None was mailed or can be: the mails are
//! marked as never asked for, and the reminder as given.

use laravel::model::{create, update};
use laravel::time::ToSpan;

use crate::domain::invitations::{code_of, hash_of, opt_out};
use crate::models::{Invitation, InvitationUse, Post, PostStage, User};

/// The greeting, which names the row when the seeder runs again; its channel; days until it
/// ends; uses; and whether it was withdrawn.
const ROWS: [(&str, &str, i64, i64, bool); 5] = [
    ("Come and see what I have been writing about.", "email", 7, 0, false),
    ("Here is my link for the reading circle.", "link", 30, 0, false),
    ("Good to have you here after the conference.", "link", 7, 1, false),
    ("The weekend walk group moved online, join us.", "link", -3, 0, false),
    ("Colleagues, this code is for our office.", "domain", 30, 0, true),
];

pub(super) async fn demo() -> laravel::Result<()> {
    let mut users = Vec::new();
    for number in 1..=10 {
        let email = format!("user{number}@example.com");
        if let Some(user) = User::first_where(User::email.eq(&email)).await? {
            users.push(user);
        }
    }
    let now = laravel::now().timestamp();
    for (at, user) in users.iter().enumerate() {
        let post = Post::query()
            .filter(Post::author_id.eq(user.id))
            .filter(Post::stage.eq(PostStage::Published))
            .order_by(Post::id)
            .first()
            .await?;
        for (slot, (greeting, channel, days, uses, revoked)) in ROWS.into_iter().enumerate() {
            let mut row = match Invitation::query()
                .filter(Invitation::sender_id.eq(user.id) & Invitation::greeting.eq(Some(greeting.to_owned())))
                .first()
                .await?
            {
                Some(row) => row,
                None => {
                    create!(Invitation {
                        sender_id: user.id,
                        channel: channel,
                        locale: "en",
                        greeting: Some(greeting.to_owned()),
                        code_hash: laravel::str::random(64),
                        code_version: 1,
                        max_uses: if channel == "domain" { 5 } else { 1 },
                        valid_days: days.abs().max(7),
                        expires_at: now,
                    })
                    .await?
                }
            };
            let code = code_of(row.id, row.code_version)?;
            update!(row {
                code_hash: hash_of(&code),
                recipient_email: (channel == "email").then(|| format!("friend{}@example.org", at + 1)),
                domain: (channel == "domain").then(|| "example.com".to_owned()),
                target_post_id: post.as_ref().filter(|_| slot == 1).map(|post| post.id),
                uses: uses,
                expires_at: now + (days * 24).hours(),
                revoked_at: revoked.then_some(now),
                reminded_at: Some(now),
                renewal_asked_at: (days < 0).then_some(now),
                opens: slot as i64,
                sent_at: (channel == "email").then_some(now),
            })
            .await?;
            if uses > 0 {
                let guest = &users[(at + 1) % users.len()];
                InvitationUse::first_or_create(
                    InvitationUse::invitation_id.eq(row.id) & InvitationUse::user_id.eq(guest.id),
                    create!(InvitationUse {
                        invitation_id: row.id,
                        user_id: guest.id,
                        contact_consent: true,
                    }),
                )
                .await?;
            }
        }
    }
    opt_out("no-invitations@example.org", None).await
}
