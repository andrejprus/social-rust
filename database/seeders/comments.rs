//! Discussions under the demo posts: branches several replies deep, a private one, an
//! anonymous one, quotes, a picture, an edited and a taken back reply, and what each account
//! has read of them. Everything goes through the same commands as a reader's own.

use super::Demo;
use super::posts::picture;
use crate::domain::comments::write::{self, Draft, Picked};
use crate::domain::comments::{self, quote, reads};
use crate::models::{Comment, Post, User};

/// What is said under one post, in the order it is said.
struct Talk {
    opening: &'static str,
    thanks: &'static str,
    follow_up: &'static str,
    agreement: &'static str,
}

const TALKS: [Talk; 5] = [
    Talk {
        opening: "This made my morning. How long did it take you to get there?",
        thanks: "Longer than I expected, but the last part was the easy one.",
        follow_up: "Did the weather hold the whole way?",
        agreement: "It usually does if you start early enough.",
    },
    Talk {
        opening: "I tried something close to this last spring and gave up halfway.",
        thanks: "Halfway is the worst place. Try again with a smaller plan.",
        follow_up: "A smaller plan is what saved mine too.",
        agreement: "Then I will start small this time.",
    },
    Talk {
        opening: "Could you write down the steps for the rest of us?",
        thanks: "I will keep notes next time and share them here.",
        follow_up: "Please include the mistakes, they are the useful part.",
        agreement: "Seconded. The mistakes teach more.",
    },
    Talk {
        opening: "The second paragraph is exactly how it feels.",
        thanks: "I rewrote it four times, so that is good to hear.",
        follow_up: "Four drafts well spent.",
        agreement: "Keep the fifth for next month.",
    },
    Talk {
        opening: "Where was this? It looks familiar.",
        thanks: "Just past the old bridge, on the quieter side.",
        follow_up: "I walk there on Sundays and never noticed.",
        agreement: "Go at dusk, it changes completely.",
    },
];

async fn said(author: u64, token: &str) -> laravel::Result<Option<Comment>> {
    Comment::query()
        .filter(Comment::author_id.eq(author))
        .filter(Comment::client_token.eq(token))
        .first()
        .await
}

/// Posts one reply, once: running the seeder again finds it, changed or taken back.
async fn say(author: u64, post: &Post, mut draft: Draft) -> laravel::Result<u64> {
    if let Some(found) = said(author, &draft.client_token).await? {
        return Ok(found.id);
    }
    let Some(access) = comments::access_to(author, post.clone()).await? else {
        return Err(laravel::abort_with(422, "A demo reader cannot see a demo post."));
    };
    draft.body = draft.body.trim().to_owned();
    let token = draft.client_token.clone();
    match write::create(&access, draft).await? {
        Ok(id) => Ok(id),
        Err(refused) => Err(laravel::abort_with(
            422,
            format!("The demo reply {token} was refused: {refused:?}"),
        )),
    }
}

fn reply(token: String, body: &str, parent: Option<u64>) -> Draft {
    Draft {
        client_token: token,
        body: body.to_owned(),
        parent,
        ..Draft::default()
    }
}

/// Writes under the post of the account at `index` and returns the replies in order.
async fn discuss(demos: &[Demo], ids: &[u64], index: usize, post: &Post) -> laravel::Result<Vec<u64>> {
    let number = index + 1;
    let author = ids[index];
    let mut friends = Vec::new();
    for (other, id) in ids.iter().copied().enumerate() {
        if other == index {
            continue;
        }
        let Some(access) = comments::access_to(id, post.clone()).await? else {
            continue;
        };
        if access.closed().await?.is_none() {
            friends.push(other);
        }
    }
    let Some(first) = friends.first().copied() else {
        return Ok(Vec::new());
    };
    // The two answer each other, so they are not ones kept apart.
    let Some(access) = comments::access_to(ids[first], post.clone()).await? else {
        return Ok(Vec::new());
    };
    let second = friends
        .iter()
        .copied()
        .find(|other| *other != first && !access.blocked.contains(&ids[*other]))
        .unwrap_or(first);
    let (one, two) = (ids[first], ids[second]);
    let talk = &TALKS[index % TALKS.len()];
    let token = |step: u8| format!("seed-{number}-{step}");

    let opening = say(one, post, reply(token(1), talk.opening, None)).await?;
    let thanks = say(author, post, reply(token(2), talk.thanks, Some(opening))).await?;
    let asked = format!("{} @{}", talk.follow_up, demos[first].handle);
    let follow_up = say(two, post, reply(token(3), &asked, Some(thanks))).await?;
    let agreed = say(one, post, reply(token(4), talk.agreement, Some(follow_up))).await?;
    let closing = "See you both there.";
    let fifth = say(author, post, reply(token(5), closing, Some(agreed))).await?;

    let line = quote::first_sentence(&post.plain_text).to_owned();
    let mut quoting = reply(token(6), "This line is the one I will remember.", None);
    quoting.quote = (!line.is_empty()).then_some(Picked {
        source: None,
        text: line,
        short: true,
    });
    let quoted = say(two, post, quoting).await?;
    let mut shy = reply(token(7), "Asking without my name: is a beginner welcome?", Some(quoted));
    shy.anonymous = true;
    let anonymous = say(one, post, shy).await?;
    let welcome = say(author, post, reply(token(8), "Always. Bring water.", Some(anonymous))).await?;

    let mut aside = reply(token(9), "Only for you: I can lend you the spare one.", None);
    aside.private = true;
    let private = say(one, post, aside).await?;
    let answer = say(
        author,
        post,
        reply(token(10), "That is kind. I will pick it up on Friday.", Some(private)),
    )
    .await?;

    // One taken back with an answer under it, which keeps its place.
    let withdrawn = say(two, post, reply(token(11), "I had the date wrong, never mind.", None)).await?;
    let kept = say(
        author,
        post,
        reply(token(12), "No harm done, it is next week.", Some(withdrawn)),
    )
    .await?;
    write::delete(two, withdrawn).await?;

    let mut shown = reply(token(13), "Here is how it looked from my side.", Some(opening));
    shown.image = (number % 3 == 1).then(|| picture(number + 3)).transpose()?;
    shown.image_alt = "A colour study made for this demo".to_owned();
    let pictured = say(one, post, shown).await?;

    // A correction, with why.
    if let Some(held) = said(author, &token(2)).await?
        && held.edited_at.is_none()
        && let Some(access) = comments::access_to(author, post.clone()).await?
    {
        let body = format!("{} Worth every step.", talk.thanks);
        if write::edit(&access, held, &body, "Added the last sentence.", 1)
            .await?
            .is_err()
        {
            return Err(laravel::abort_with(422, "A demo correction was refused."));
        }
    }

    Ok(vec![
        opening, thanks, follow_up, agreed, fifth, quoted, anonymous, welcome, private, answer, kept, pictured,
    ])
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
    for (index, author) in ids.iter().copied().enumerate() {
        let client = format!("demo-post-{}-blocks", index + 1);
        let found = Post::query()
            .filter(Post::author_id.eq(author))
            .filter(Post::client_id.eq(client.as_str()))
            .first()
            .await?;
        let Some(post) = found else {
            continue;
        };
        let said = discuss(demos, &ids, index, &post).await?;
        let Some(access) = comments::access_to(author, post).await? else {
            continue;
        };
        // The author has seen all but the newest, and left the first branch open.
        if let Some((_, seen)) = said.split_last() {
            reads::mark(&access, seen).await?;
        }
        if let Some(root) = said.first() {
            reads::set_view(&access, *root, "open").await?;
        }
    }

    Ok(())
}
