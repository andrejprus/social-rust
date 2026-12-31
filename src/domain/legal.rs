//! The published texts of the terms and the privacy policy. A revision that was published is
//! never changed: a new text is a new revision, so that what somebody agreed to can be shown.

use laravel::db;
use laravel::model::create;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::LegalRevision;
use crate::translations;

pub const TERMS: &str = "terms";
pub const PRIVACY: &str = "privacy";

/// The revision of the placeholder texts, to be replaced by the owner's before the launch.
const PLACEHOLDER: &str = "2026-12-29";

/// The revision in force: the latest that has taken effect.
pub async fn current(document: &str) -> laravel::Result<Option<String>> {
    let now = laravel::now().timestamp();
    let rows = LegalRevision::query()
        .filter(LegalRevision::document.eq(document))
        .get()
        .await?;

    Ok(rows
        .iter()
        .filter(|row| row.effective_from <= now)
        .max_by_key(|row| (row.effective_from, row.id))
        .map(|row| row.revision.clone()))
}

/// A published text in `locale`, else in English. A revision that has not taken effect yet is
/// not published.
pub async fn text(document: &str, revision: &str, locale: &str) -> laravel::Result<Option<LegalRevision>> {
    let now = laravel::now().timestamp();
    let rows = LegalRevision::query()
        .filter(LegalRevision::document.eq(document))
        .filter(LegalRevision::revision.eq(revision))
        .get()
        .await?;
    let of = |locale: &str| {
        rows.iter()
            .find(|row| row.locale == locale && row.effective_from <= now)
            .cloned()
    };

    Ok(of(locale).or_else(|| of("en")))
}

/// Publishes one revision in every language given, all of them or none.
pub async fn publish(
    document: &str,
    revision: &str,
    effective_from: Timestamp,
    texts: &[(&str, &str)],
) -> laravel::Result<()> {
    db::transaction(async |_| {
        for (locale, body) in texts {
            create!(LegalRevision {
                document: document,
                revision: revision,
                locale: *locale,
                body: *body,
                checksum: checksum(body),
                effective_from: effective_from,
            })
            .await?;
        }

        Ok(())
    })
    .await
}

pub fn checksum(body: &str) -> String {
    Sha256::digest(body.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The first revision, in every language that ships. It keeps the number agreed to so far, so
/// that nobody is asked again for texts that did not change.
pub async fn publish_placeholders() -> laravel::Result<()> {
    let effective: Timestamp = "2026-12-28T22:00:00Z".parse()?;
    let locales: Vec<String> = translations::locales()?.into_keys().collect();
    for (document, key) in [(TERMS, "document.terms_text"), (PRIVACY, "document.privacy_text")] {
        let mut texts = Vec::new();
        for locale in &locales {
            let body = translations::messages(locale, "en")?
                .get(key)
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            texts.push((locale.as_str(), body));
        }
        let texts: Vec<_> = texts.iter().map(|(locale, body)| (*locale, body.as_str())).collect();
        publish(document, PLACEHOLDER, effective, &texts).await?;
    }

    Ok(())
}
