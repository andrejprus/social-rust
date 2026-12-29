//! Putting two versions of a post together, block by block. Blocks are told apart by their
//! keys alone, which stay with a block for as long as it lives.

use std::collections::HashMap;

use serde::Serialize;

use super::content::Block;

/// One place of a merged post.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Piece {
    /// Both sides agree, or only one of them changed it.
    Clean { block: Block },
    /// Both changed it, differently. `None` is a side that removed it.
    Conflict {
        key: String,
        mine: Option<Block>,
        theirs: Option<Block>,
    },
}

fn by_key(blocks: &[Block]) -> HashMap<&str, &Block> {
    blocks.iter().map(|block| (block.key(), block)).collect()
}

/// The keys of `first` in their order, with those only `second` has placed after the block
/// they follow there.
fn woven<'a>(first: &'a [Block], second: &'a [Block]) -> Vec<&'a str> {
    let mut order: Vec<&str> = first.iter().map(Block::key).collect();
    let mut after: Option<&str> = None;
    for block in second {
        let key = block.key();
        if !order.contains(&key) {
            let at = after
                .and_then(|before| order.iter().position(|known| *known == before))
                .map_or(0, |at| at + 1);
            order.insert(at, key);
        }
        after = Some(key);
    }

    order
}

/// The changes made to `base` by two sides. Independent changes, insertions included, are
/// taken together; a block both sides changed is left for a person to decide. Without the
/// version both started from, nothing tells an addition from a removal, so every block the
/// two do not share is left to that person.
pub fn merge(base: Option<&[Block]>, mine: &[Block], theirs: &[Block]) -> Vec<Piece> {
    let known = base.is_some();
    let (before, ours, others) = (by_key(base.unwrap_or_default()), by_key(mine), by_key(theirs));
    woven(theirs, mine)
        .into_iter()
        .filter_map(|key| {
            let (old, mine, theirs) = (
                before.get(key).copied(),
                ours.get(key).copied(),
                others.get(key).copied(),
            );
            let chosen = if mine == theirs || (known && mine == old) {
                theirs
            } else if known && theirs == old {
                mine
            } else {
                return Some(Piece::Conflict {
                    key: key.to_owned(),
                    mine: mine.cloned(),
                    theirs: theirs.cloned(),
                });
            };

            chosen.map(|block| Piece::Clean { block: block.clone() })
        })
        .collect()
}

/// How one block of two drafts differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Difference {
    Same,
    Changed,
    OnlyHere,
    OnlyThere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pair {
    pub key: String,
    pub difference: Difference,
    pub here: Option<Block>,
    pub there: Option<Block>,
}

/// Two drafts side by side, block by block.
pub fn compare(here: &[Block], there: &[Block]) -> Vec<Pair> {
    let (mine, theirs) = (by_key(here), by_key(there));
    woven(here, there)
        .into_iter()
        .map(|key| {
            let (here, there) = (mine.get(key).copied().cloned(), theirs.get(key).copied().cloned());
            let difference = match (&here, &there) {
                (Some(one), Some(other)) if one == other => Difference::Same,
                (Some(_), Some(_)) => Difference::Changed,
                (Some(_), None) => Difference::OnlyHere,
                _ => Difference::OnlyThere,
            };

            Pair {
                key: key.to_owned(),
                difference,
                here,
                there,
            }
        })
        .collect()
}

/// `here` with exactly the chosen differences taken over from `there`.
pub fn take(here: &[Block], there: &[Block], chosen: &[String]) -> Vec<Block> {
    compare(here, there)
        .into_iter()
        .filter_map(|pair| {
            if chosen.contains(&pair.key) {
                pair.there
            } else {
                pair.here
            }
        })
        .collect()
}
