//! Discussions under the demo posts: branches several replies deep, a private one, an
//! anonymous one, quotes, a picture, an edited and a taken back reply, and what each account
//! has read of them. Everything goes through the same commands as a reader's own.

use super::Demo;
use super::posts::picture;
use crate::domain::comments::controls::{self, Settings};
use crate::domain::comments::follows::{self, Wanted};
use crate::domain::comments::promotion;
use crate::domain::comments::write::{self, Draft, Picked};
use crate::domain::comments::{self, Access, Closed, curation, quote, reads};
use crate::models::{Comment, CommentHide, CommentMark, CommentSetting, Post, PromotionRequest, ThreadState, User};
use laravel::db::col;
use laravel::model::update;
use laravel::time::ToSpan;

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
        if matches!(
            access.closed(None).await?,
            None | Some(Closed::Ended | Closed::NotYet | Closed::Mentioned)
        ) {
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

/// A pinned reply, a question and its answer, notes and a link between two branches. Kept
/// as they are once anything was marked under the post.
async fn curate(access: &Access, index: usize, said: &[u64]) -> laravel::Result<()> {
    let marked = CommentMark::query()
        .filter(CommentMark::post_id.eq(access.post.id))
        .exists()
        .await?;
    let [opening, thanks, follow_up, _, _, quoted, _, welcome, .., pictured] = *said else {
        return Ok(());
    };
    if marked {
        return Ok(());
    }
    let refused = |_| laravel::abort_with(422, "A demo mark was refused.");
    let held = |id: u64| async move { Comment::find_or_fail(id).await };
    curation::pin(access, &held(welcome).await?).await?.map_err(refused)?;
    curation::annotate(access, &held(pictured).await?, "A picture added for context.")
        .await?
        .map_err(refused)?;
    curation::link(access, &held(quoted).await?, &held(opening).await?)
        .await?
        .map_err(refused)?;
    // The openings that ask something.
    let talk = index % TALKS.len();
    if !TALKS[talk].opening.ends_with('?') {
        return Ok(());
    }
    let mut root = held(opening).await?;
    update!(root { is_question: true }).await?;
    curation::clarify(access, &held(follow_up).await?, true)
        .await?
        .map_err(refused)?;
    curation::justify(access, &held(thanks).await?, "Measured over the last three attempts.")
        .await?
        .map_err(refused)?;
    // One of the questions is left open.
    if talk != 2 {
        curation::solve(access, &held(thanks).await?).await?.map_err(refused)?;
    }

    Ok(())
}

/// The author follows their own discussion and hears of its outcomes, follows one branch
/// until it is answered and mutes another.
async fn follow(access: &Access, said: &[u64]) -> laravel::Result<()> {
    if !follows::of(access.viewer, access.post.id).await?.is_empty() {
        return Ok(());
    }
    let [opening, .., quoted, _, _, _, _, _, _] = *said else {
        return Ok(());
    };
    let choices = [
        (follows::WHOLE_POST, follows::FOLLOW),
        (opening, follows::FOLLOW),
        (quoted, follows::MUTE),
    ];
    for (root, mode) in choices {
        let wanted = Wanted {
            root,
            mode: Some(mode),
            until_solved: true,
            notify_outcome: true,
        };
        if !follows::set(access, wanted).await? {
            return Err(laravel::abort_with(422, "A demo follow was refused."));
        }
    }

    Ok(())
}

/// The author asks the writers of the first branch whether it may become a post; they have
/// not answered yet. Kept as it is once asked.
async fn ask_to_promote(access: &Access, said: &[u64]) -> laravel::Result<()> {
    let Some(root) = said.first().copied() else {
        return Ok(());
    };
    let asked = PromotionRequest::first_where(PromotionRequest::root_id.eq(root)).await?;
    if asked.is_none() && promotion::ask(access, root).await?.is_err() {
        return Err(laravel::abort_with(422, "A demo request for consent was refused."));
    }

    Ok(())
}

/// A note written and then worded anew, so that a replaced mark exists.
async fn reword(access: &Access, said: &[u64]) -> laravel::Result<()> {
    let replaced = CommentMark::query()
        .filter(CommentMark::post_id.eq(access.post.id))
        .filter(col("comment_marks.replaced_at").is_not_null())
        .exists()
        .await?;
    let Some(pictured) = said.last().copied().filter(|_| !replaced) else {
        return Ok(());
    };
    let reply = Comment::find_or_fail(pictured).await?;
    for note in ["A picture of the route.", "A picture added for context."] {
        if curation::annotate(access, &reply, note).await?.is_err() {
            return Err(laravel::abort_with(422, "A demo note was refused."));
        }
    }

    Ok(())
}

/// Every writer of the quoting branch agrees, and the draft it becomes is made.
async fn promote(access: &Access, said: &[u64]) -> laravel::Result<()> {
    let [_, _, _, _, _, root, ..] = *said else {
        return Ok(());
    };
    let held = || {
        PromotionRequest::query()
            .filter(PromotionRequest::root_id.eq(root))
            .get()
    };
    if !held().await?.is_empty() {
        return Ok(());
    }
    let refused = |_| laravel::abort_with(422, "A demo request for consent was refused.");
    promotion::ask(access, root).await?.map_err(refused)?;
    for request in held().await?.into_iter() {
        if request.status == promotion::PENDING {
            promotion::answer(request.participant_id, request.id, true)
                .await?
                .map_err(refused)?;
        }
    }

    Ok(())
}

/// The author puts one reply out of sight and keeps the answers inside one branch folded.
async fn tidy(access: &Access, said: &[u64]) -> laravel::Result<()> {
    let [opening, _, follow_up, agreed, ..] = *said else {
        return Ok(());
    };
    if CommentHide::first_where(CommentHide::user_id.eq(access.viewer))
        .await?
        .is_none()
    {
        reads::hide(access.viewer, agreed, true).await?;
    }
    let kept = ThreadState::query()
        .filter(ThreadState::user_id.eq(access.viewer))
        .filter(ThreadState::root_id.eq(opening))
        .first()
        .await?;
    if kept.is_none_or(|state| state.folded.is_none()) {
        reads::set_folded(access, opening, &[follow_up]).await?;
    }

    Ok(())
}

/// The post the account published under this key.
async fn demo_post(author: u64, client: &str) -> laravel::Result<Option<Post>> {
    Post::query()
        .filter(Post::author_id.eq(author))
        .filter(Post::client_id.eq(client))
        .first()
        .await
}

/// Keeps what is already decided: a change made since the last run stands.
async fn decide(post: &Post, wanted: Settings) -> laravel::Result<()> {
    let held = CommentSetting::first_where(CommentSetting::post_id.eq(post.id)).await?;
    if held.is_none()
        && let Some(access) = comments::access_to(post.author_id, post.clone()).await?
        && controls::save(&access, wanted).await?.is_err()
    {
        return Err(laravel::abort_with(422, "A demo discussion setting was refused."));
    }

    Ok(())
}

/// The other demo posts show the states that take replies from nobody, or from few.
async fn narrowed(index: usize, post: &Post) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let mut wanted = Settings::default();
    match index % 3 {
        0 => {
            wanted.closes_at = Some(now - 1.hours());
            wanted.note = Some("Thanks everybody, this one is settled.".to_owned());
        }
        1 => wanted.opens_at = Some(now + (24 * 30).hours()),
        _ => wanted.policy = controls::MENTIONED.to_owned(),
    }

    decide(post, wanted).await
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
        if let Some(other) = demo_post(author, &format!("demo-post-{}-2", index + 1)).await? {
            narrowed(index, &other).await?;
        }
        let Some(post) = demo_post(author, &format!("demo-post-{}-blocks", index + 1)).await? else {
            continue;
        };
        let said = discuss(demos, &ids, index, &post).await?;
        let now = laravel::now().timestamp();
        // Open now with every setting filled: a closing time far off, a branch that outlasts it.
        let open = Settings {
            opens_at: Some(now - 24.hours()),
            closes_at: Some(now + (24 * 365 * 3).hours()),
            note: Some("Closed for the season, thank you all.".to_owned()),
            open_root: said.first().copied(),
            multiple: index % 2 == 0,
            ..Settings::default()
        };
        decide(&post, open).await?;
        let Some(access) = comments::access_to(author, post).await? else {
            continue;
        };
        curate(&access, index, &said).await?;
        follow(&access, &said).await?;
        ask_to_promote(&access, &said).await?;
        // The author has seen all but the newest, and left the first branch open.
        if let Some((_, seen)) = said.split_last() {
            reads::mark(&access, seen).await?;
        }
        if let Some(root) = said.first() {
            reads::set_view(&access, *root, "open").await?;
        }
        reword(&access, &said).await?;
        // One discussion shows a branch already made into a draft, and one a tidied reading.
        if index == 0 {
            promote(&access, &said).await?;
        }
        if index == 1 {
            tidy(&access, &said).await?;
        }
    }

    Ok(())
}
