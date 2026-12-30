use laravel::db::Transaction;

/// Columns that deleting a referenced row or a scheduled sweep looks rows up by.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for (name, columns) in [
        ("friend_requests", &["max_user_id"][..]),
        ("circle_changes", &["member_id"][..]),
        ("post_revisions", &["editor_id"][..]),
        ("post_audience_changes", &["actor_id"][..]),
        ("poll_options", &["media_asset_id"][..]),
        ("post_link_cards", &["link_card_id"][..]),
        ("feed_preferences", &["last_post_id"][..]),
        ("feed_rules", &["except_author_id"][..]),
        ("feed_choices", &["post_id"][..]),
        ("feed_sets", &["forked_from_id"][..]),
        ("comment_reads", &["comment_id"][..]),
        ("thread_states", &["root_id"][..]),
        ("comment_marks", &["created_by"][..]),
        ("comment_links", &["created_by"][..]),
        ("promotion_requests", &["new_post_id"][..]),
        ("promotion_requests", &["requested_by"][..]),
        ("comment_hides", &["comment_id"][..]),
        ("reaction_sets", &["created_by"][..]),
        ("reaction_set_assignments", &["created_by"][..]),
        ("notifications", &["actor_id"][..]),
        ("alert_contacts", &["contact_id"][..]),
        ("email_verifications", &["queued_at"][..]),
        ("media_assets", &["loose_since"][..]),
        ("feed_changes", &["kind", "post_id"][..]),
        ("privacy_bulk_changes", &["status", "updated_at"][..]),
    ] {
        tx.schema()
            .alter(name, |table| {
                table.index(columns.to_vec());
            })
            .await?;
    }

    Ok(())
}
