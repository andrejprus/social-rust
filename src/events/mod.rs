use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// Two people became friends. Dispatched once, after the change is stored.
#[derive(Event)]
pub struct FriendshipEstablished {
    pub first: u64,
    pub second: u64,
}

/// A friendship ended, by either side or by a block. Whatever it alone allowed ends with it.
#[derive(Event)]
pub struct FriendshipEnded {
    pub first: u64,
    pub second: u64,
}

/// Somebody sent friend requests faster than a person would; moderation reads this later.
#[derive(Event)]
pub struct MassFriendRequests {
    pub user: u64,
}

/// A post can now be read by its audience. Dispatched once its time to take it back is over.
#[derive(Event)]
pub struct PostPublished {
    pub post_id: u64,
}

/// The words or pictures of a published post changed, or it came back into view. Whatever
/// keeps a copy of them takes the new one.
#[derive(Event)]
pub struct PostChanged {
    pub post_id: u64,
    /// `minor` or `major`.
    pub edit_kind: &'static str,
}

/// A post stopped being shown: taken back, archived or deleted.
#[derive(Event)]
pub struct PostWithdrawn {
    pub post_id: u64,
}

/// A post signed by several people stopped being shown; its co-authors are to know.
#[derive(Event)]
pub struct CoauthoredPostWithdrawn {
    pub post_id: u64,
    pub user_ids: Vec<u64>,
}

/// A post ends soon; its author is to know.
#[derive(Event)]
pub struct PostExpiring {
    pub post_id: u64,
}

/// A person was mentioned in a post they can read. Never for a draft, and at most once a
/// day for one post and person.
#[derive(Event)]
pub struct MentionSignalled {
    pub post_id: u64,
    pub user_id: u64,
}

/// Somebody approved, refused or left the signature of a published post.
#[derive(Event)]
pub struct PostSignersChanged {
    pub post_id: u64,
}

/// The votes of a poll of a post changed.
#[derive(Event)]
pub struct PostCountersChanged {
    pub post_id: u64,
}

/// Who may read a published post changed. Whatever keeps a copy or a preview drops it.
#[derive(Event)]
pub struct PostAudienceChanged {
    pub post_id: u64,
}
