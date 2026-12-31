//! What a browser holds after opening a letter's link: for which letter, and until when its
//! page may be used to confirm. It gives no right by itself; every use asks again whose the
//! letter is and whether it still counts.

use laravel::config;
use laravel::prelude::*;
use laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use crate::config::verification::VerificationConfig;

const KEY: &str = "email_flows";
/// Kept to what a person has open; the oldest gives way. It bounds what a session stores.
const KEPT: usize = 8;

#[derive(Clone, Serialize, Deserialize)]
pub struct Flow {
    /// Names the flow within its session; not a secret and no right by itself.
    pub id: String,
    pub issue: u64,
    /// Unix seconds.
    pub until: i64,
    /// This browser confirmed the address through it.
    pub done: bool,
}

impl Flow {
    pub fn has_lapsed(&self) -> bool {
        self.until <= laravel::now().timestamp().as_second()
    }
}

fn all(session: &Session) -> Vec<Flow> {
    session.get::<Vec<Flow>>(KEY).unwrap_or_default()
}

pub fn find(session: &Session, id: &str) -> Option<Flow> {
    all(session).into_iter().find(|flow| flow.id == id)
}

fn keep(session: &Session, flow: Flow) {
    let mut flows = all(session);
    flows.retain(|kept| kept.id != flow.id);
    if flows.len() >= KEPT {
        flows.retain(|kept| !kept.has_lapsed());
    }
    let excess = (flows.len() + 1).saturating_sub(KEPT);
    flows.drain(..excess);
    flows.push(flow);
    session.put(KEY, flows);
}

/// Each opening of a link gets a flow of its own, so that two tabs do not take each other's.
pub fn open(session: &Session, issue: u64) -> String {
    let minutes = config().section::<VerificationConfig>().preview_minutes;
    let flow = Flow {
        id: laravel::str::random(32),
        issue,
        until: laravel::now().plus(minutes.minutes()).timestamp().as_second(),
        done: false,
    };
    let id = flow.id.clone();
    keep(session, flow);

    id
}

/// Takes a flow into a session that was made anew, with the time it had left.
pub fn carry(session: &Session, flow: Flow) {
    keep(session, flow);
}

pub fn finish(session: &Session, mut flow: Flow) {
    flow.done = true;
    keep(session, flow);
}

pub fn close(session: &Session, id: &str) {
    let mut flows = all(session);
    flows.retain(|kept| kept.id != id);
    session.put(KEY, flows);
}
