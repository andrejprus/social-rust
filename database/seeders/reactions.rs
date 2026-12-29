//! How each demo account reacts, and reactions of every kind on posts and replies of others.
//! Running it again adds nothing and leaves a choice made since alone.

use super::Demo;
use crate::domain::reactions::{self, Prefs, builtin, prefs};
use crate::models::{Comment, Post, Reaction, ReactionPrefs, User};

/// Posts and replies each account reacts to.
const POSTS_EACH: usize = 4;
const REPLIES_EACH: usize = 3;

async fn choose(user: u64, index: usize) -> laravel::Result<()> {
    if ReactionPrefs::first_where(ReactionPrefs::user_id.eq(user))
        .await?
        .is_some()
    {
        return Ok(());
    }
    let chosen = Prefs {
        preferred: builtin::KEYS[index % builtin::KEYS.len()].to_owned(),
        // Most let their name show, so that the lists of people have something to list.
        visible_to: prefs::AUDIENCES[[2, 1, 2, 0, 2, 1, 2, 0, 2, 2][index % 10]].to_owned(),
        show_counts: index != 3,
        hide_until_voted: index == 4,
        animate: index != 5,
        vibrate: index == 6,
        in_activity: index == 7,
    };
    prefs::save(user, &chosen).await?;

    Ok(())
}

/// Gives `user` a sign on up to `most` of the targets, passing over what they cannot see.
async fn react(user: u64, index: usize, kind: &str, keys: &[String], most: usize) -> laravel::Result<()> {
    let mut given = 0;
    for (place, key) in keys.iter().enumerate() {
        if given == most {
            break;
        }
        let Some(target) = reactions::target(user, kind, key).await? else {
            continue;
        };
        given += 1;
        let held = Reaction::query()
            .filter(Reaction::user_id.eq(user))
            .filter(Reaction::target_type.eq(target.kind))
            .filter(Reaction::target_id.eq(target.id))
            .exists()
            .await?;
        if !held {
            let sign = builtin::KEYS[(index + place) % builtin::KEYS.len()];
            reactions::apply(user, &target, sign, true, false).await?;
        }
    }

    Ok(())
}

pub(super) async fn demo(demos: &[Demo]) -> laravel::Result<()> {
    let mut ids = Vec::new();
    for number in 1..=demos.len() {
        let email = format!("user{number}@example.com");
        let Some(user) = User::first_where(User::email.eq(email)).await? else {
            return Ok(());
        };
        ids.push(user.id);
    }
    let mut posts = Vec::new();
    for (index, author) in ids.iter().copied().enumerate() {
        let client = format!("demo-post-{}-blocks", index + 1);
        let found = Post::query()
            .filter(Post::author_id.eq(author))
            .filter(Post::client_id.eq(client.as_str()))
            .first()
            .await?;
        posts.extend(found);
    }
    let replies: Vec<Comment> = Comment::query()
        .filter(Comment::post_id.is_in(posts.iter().map(|post| post.id).collect::<Vec<_>>()))
        .order_by(Comment::id)
        .get()
        .await?
        .into_iter()
        .collect();
    for (index, user) in ids.iter().copied().enumerate() {
        choose(user, index).await?;
        // Each starts somewhere else, so that posts gather different numbers of signs.
        let others: Vec<String> = posts
            .iter()
            .cycle()
            .skip(index / 2)
            .take(posts.len())
            .filter(|post| post.author_id != user)
            .map(|post| post.public_id.clone())
            .collect();
        react(user, index, reactions::POST, &others, POSTS_EACH).await?;
        let answers: Vec<String> = replies
            .iter()
            .skip(index)
            .filter(|reply| reply.author_id != Some(user))
            .map(|reply| reply.id.to_string())
            .collect();
        react(user, index, reactions::COMMENT, &answers, REPLIES_EACH).await?;
    }

    Ok(())
}
