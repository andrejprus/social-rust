//! Where the Inertia server-side rendering server listens.
//!
//! The framework's default port belongs to whichever application claims it first, so this
//! one uses its own; `vite.config.ts` reads the same variable when it builds the server.

pub struct SsrConfig {
    pub url: String,
}

impl SsrConfig {
    pub const DEFAULT_URL: &'static str = "http://127.0.0.1:13715";
}
