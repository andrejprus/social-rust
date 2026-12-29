//! Which blocks an author reaches for, so that the palette can raise them.

use laravel::db::col;
use laravel::model::{create, update};

use super::content::{self, Block};
use crate::models::PostBlockUsage;

/// Counts the blocks that are new with this save. A block that was already there is not
/// counted again.
pub async fn count_usage(author: u64, before: &[Block], after: &[Block]) -> laravel::Result<()> {
    let known: std::collections::HashSet<&str> = content::walk(before).into_iter().map(Block::key).collect();
    let mut added = std::collections::BTreeMap::new();
    for block in content::walk(after) {
        if !known.contains(block.key()) {
            *added.entry(block.kind()).or_insert(0_i64) += 1;
        }
    }
    for (kind, uses) in added {
        let existing = PostBlockUsage::query()
            .filter(PostBlockUsage::user_id.eq(author))
            .filter(col("post_block_usages.block_type").eq(kind))
            .first()
            .await?;
        match existing {
            Some(mut row) => {
                let total = row.uses + uses;
                update!(row { uses: total }).await?;
            }
            None => {
                create!(PostBlockUsage {
                    user_id: author,
                    block_type: kind,
                    uses: uses,
                })
                .await?;
            }
        }
    }

    Ok(())
}

/// The kinds of block the author uses, the most used first.
pub async fn frequent(author: u64) -> laravel::Result<Vec<String>> {
    Ok(PostBlockUsage::query()
        .filter(PostBlockUsage::user_id.eq(author))
        .order_by(PostBlockUsage::uses.desc())
        .order_by(PostBlockUsage::block_type)
        .get()
        .await?
        .iter()
        .map(|row| row.block_type.clone())
        .collect())
}
