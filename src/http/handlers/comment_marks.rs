//! Curating a discussion: pins, solutions, notes and links between branches. Each asks for a
//! reply the reader is shown; who may do what is decided in the domain.

use laravel::lang;
use laravel::prelude::*;

use super::posts::invalid;
use crate::domain::comments::curation::{self, Refused};
use crate::domain::comments::{self, Access};
use crate::domain::email_verification::ensure_can_publish;
use crate::models::{Comment, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Note {
    note: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Pair {
    #[validate(required)]
    from: u64,
    #[validate(required)]
    to: u64,
}

async fn shown(user: &User, id: u64) -> laravel::Result<(Access, Comment)> {
    ensure_can_publish(user)?;
    match comments::find(user.id, id).await? {
        Some(found) => Ok(found),
        None => Err(laravel::abort(404)),
    }
}

fn answer(outcome: Result<(), Refused>) -> laravel::Result<Redirect> {
    match outcome {
        Ok(()) => Ok(Redirect::back()),
        Err(Refused::Forbidden) => Err(laravel::abort(403)),
        Err(Refused::NotAQuestion) => Err(invalid("comment", lang::get!("comments.not_a_question"))),
        Err(Refused::Note) => Err(invalid("note", lang::get!("comments.bad_note"))),
        Err(Refused::Link) => Err(invalid("to", lang::get!("comments.bad_link"))),
        Err(Refused::Private) => Err(invalid("comment", lang::get!("comments.private_solution"))),
    }
}

pub mod pin {
    use super::*;

    pub async fn update(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::pin(&access, &comment).await?)
    }

    pub async fn destroy(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::unpin(&access, &comment).await?)
    }
}

pub mod solution {
    use super::*;

    pub async fn update(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::solve(&access, &comment).await?)
    }

    /// The question is open again.
    pub async fn destroy(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::reopen(&access, &comment).await?)
    }
}

pub mod clarification {
    use super::*;

    pub async fn update(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::clarify(&access, &comment, true).await?)
    }

    pub async fn destroy(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::clarify(&access, &comment, false).await?)
    }
}

pub mod editorial {
    use super::*;

    /// An empty note takes the note off.
    pub async fn update(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
        Valid(form): Valid<Note>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::annotate(&access, &comment, form.note.as_deref().unwrap_or_default()).await?)
    }
}

pub mod justification {
    use super::*;

    pub async fn store(
        Authenticated(user): Authenticated<User>,
        Params(id): Params<u64>,
        Valid(form): Valid<Note>,
    ) -> laravel::Result<Redirect> {
        let (access, comment) = shown(&user, id).await?;
        answer(curation::justify(&access, &comment, form.note.as_deref().unwrap_or_default()).await?)
    }
}

pub mod link {
    use super::*;

    pub async fn store(
        Authenticated(user): Authenticated<User>,
        Valid(form): Valid<Pair>,
    ) -> laravel::Result<Redirect> {
        let (access, from) = shown(&user, form.from).await?;
        let (_, to) = shown(&user, form.to).await?;
        answer(curation::link(&access, &from, &to).await?)
    }

    pub async fn destroy(
        Authenticated(user): Authenticated<User>,
        Params((from, to)): Params<(u64, u64)>,
    ) -> laravel::Result<Redirect> {
        let (access, _) = shown(&user, from).await?;
        answer(curation::unlink(&access, from, to).await?)
    }
}
