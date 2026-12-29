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
