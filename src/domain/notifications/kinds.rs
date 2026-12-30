//! Every sort of event, with what it is about and how loudly it may speak.

/// What an event is about; the reader sets channels by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Security,
    Replies,
    Mentions,
    Comments,
    Reactions,
    Friends,
    Posts,
    Marketing,
}

impl Topic {
    pub const ALL: [Self; 8] = [
        Self::Security,
        Self::Replies,
        Self::Mentions,
        Self::Comments,
        Self::Reactions,
        Self::Friends,
        Self::Posts,
        Self::Marketing,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::Replies => "replies",
            Self::Mentions => "mentions",
            Self::Comments => "comments",
            Self::Reactions => "reactions",
            Self::Friends => "friends",
            Self::Posts => "posts",
            Self::Marketing => "marketing",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|topic| topic.as_str() == text)
    }

    /// Service notices that nobody can switch off.
    pub fn mandatory(self) -> bool {
        self == Self::Security
    }

    /// Speaks to the reader, so a phone may ring for it unless they say otherwise.
    pub fn direct(self) -> bool {
        matches!(self, Self::Replies | Self::Mentions | Self::Friends)
    }
}

macro_rules! kinds {
    ($($kind:ident => $name:literal, $topic:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Kind {
            $($kind,)*
        }

        impl Kind {
            pub fn parse(text: &str) -> Option<Self> {
                match text {
                    $($name => Some(Self::$kind),)*
                    _ => None,
                }
            }

            /// How it is stored; its words are `notification.kind_<name>`.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$kind => $name,)*
                }
            }

            pub fn topic(self) -> Topic {
                match self {
                    $(Self::$kind => Topic::$topic,)*
                }
            }
        }
    };
}

kinds! {
    NewDevice => "new_device", Security;
    PasswordChanged => "password_changed", Security;
    PasswordReset => "password_reset", Security;
    TwoFactorEnabled => "two_factor_enabled", Security;
    TwoFactorDisabled => "two_factor_disabled", Security;
    RecoveryCodesRegenerated => "recovery_codes_regenerated", Security;
    RecoveryCodeUsed => "recovery_code_used", Security;
    EmailChanged => "email_changed", Security;
    BackupAdded => "backup_added", Security;
    BackupRemoved => "backup_removed", Security;
    HandleDisputeFiled => "handle_dispute_filed", Security;
    Reply => "reply", Replies;
    ThreadReply => "thread_reply", Replies;
    CommentMention => "comment_mention", Mentions;
    PostMention => "post_mention", Mentions;
    PostComment => "post_comment", Comments;
    FollowedReply => "followed_reply", Comments;
    OutcomeReached => "outcome", Comments;
    Reaction => "reaction", Reactions;
    FriendRequest => "friend_request", Friends;
    FriendAccepted => "friend_accepted", Friends;
    Introduction => "introduction", Friends;
    NewFollower => "new_follower", Friends;
    FollowRequest => "follow_request", Friends;
    CoauthorInvite => "coauthor_invite", Posts;
    CoauthorWithdrawn => "coauthor_withdrawn", Posts;
    PostExpiring => "post_expiring", Posts;
    PromotionAsked => "promotion_request", Posts;
}

impl Kind {
    /// The events that speak to the reader by name.
    pub fn direct(self) -> bool {
        matches!(
            self,
            Self::Reply
                | Self::CommentMention
                | Self::PostMention
                | Self::FriendRequest
                | Self::Introduction
                | Self::FollowRequest
                | Self::CoauthorInvite
                | Self::PromotionAsked
        )
    }

    /// 2 for what protects the account, 1 for what speaks to the reader, else 0.
    pub fn priority(self) -> i64 {
        match self {
            _ if self.topic() == Topic::Security => 2,
            _ if self.direct() => 1,
            _ => 0,
        }
    }

    /// Whether it may leave the portal by mail. Security events have mails of their own.
    pub fn mailed(self) -> bool {
        self.topic() != Topic::Security
    }

    /// Whether a browser may be told of it.
    pub fn pushed(self) -> bool {
        self.topic() != Topic::Security
    }
}
