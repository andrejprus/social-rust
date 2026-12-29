use laravel::model::create;

use crate::models::{NavigationPreference, User};

/// Pinned sections and a sidebar of every shape. What the owner arranged later stays.
pub(super) async fn demo(user: &User, number: usize) -> laravel::Result<()> {
    const PINS: [&str; 5] = [
        "events,forum,saved",
        "photos,articles",
        "learning,jobs,plans",
        "places,trips",
        "games,polls,journal",
    ];
    NavigationPreference::first_or_create(
        NavigationPreference::user_id.eq(user.id),
        create!(NavigationPreference {
            user_id: user.id,
            pinned: PINS[number % PINS.len()],
            sidebar_collapsed: number.is_multiple_of(7),
            sidebar_width: ["standard", "narrow", "wide"][number % 3],
        }),
    )
    .await?;

    Ok(())
}
