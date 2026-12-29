use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

/// SQLite is the only database this application may use (see AGENTS.md).
#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    database.default = "sqlite".to_owned();

    database
        .add_connection("sqlite", ConnectionConfig::new(URL))
        .apply_env(env);

    database
}

const URL: &str = "sqlite://storage/app/database.sqlite?mode=rwc&busy_timeout=5000";
