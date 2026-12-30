//! The name index. Whatever writes a name calls [`refresh`] in the same transaction; the rows
//! of a deleted account go with it.

use laravel::db::{self, col};

use super::words::words;

/// Indexes the names `user` has now, in place of what was there.
pub async fn refresh(user: u64) -> laravel::Result<()> {
    let name: Vec<String> = db::table("users")
        .filter(col("users.id").eq(user))
        .pluck("name")
        .await?;
    let latin: Vec<Option<String>> = db::table("profiles")
        .filter(col("profiles.user_id").eq(user))
        .pluck("latin_name")
        .await?;
    let shown = words(name.first().map_or("", String::as_str));
    let spelled = words(latin.first().and_then(Option::as_deref).unwrap_or_default());

    db::table("name_tokens")
        .filter(col("name_tokens.user_id").eq(user))
        .delete()
        .await?;
    let rows = shown.iter().map(|word| (word, "name")).chain(
        spelled
            .iter()
            .filter(|word| !shown.contains(word))
            .map(|word| (word, "latin")),
    );
    for (word, source) in rows {
        db::table("name_tokens")
            .insert(db::values! {
                user_id: user,
                token: word.as_str(),
                source: source,
            })
            .await?;
    }

    Ok(())
}
