use laravel::db::seeder;

/// No accounts are seeded: a known password must never exist by default.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    Ok(())
}
