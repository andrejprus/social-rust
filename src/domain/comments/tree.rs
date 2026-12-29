//! The shape of a discussion, worked out from the rows a reader may know of and nothing else,
//! so that every count, order and page is of what they see.

use std::collections::HashMap;

use laravel::time::Timestamp;

/// One row as the tree takes it.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub id: u64,
    pub parent: Option<u64>,
    pub author: Option<u64>,
    /// Its words are shown; otherwise it is at most an empty place.
    pub shown: bool,
    pub at: Timestamp,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub row: Row,
    pub depth: usize,
    /// Shown replies anywhere below.
    pub replies: u64,
    /// The direct ones kept, in the order they are read.
    pub children: Vec<u64>,
}

/// A branch of the root: when something was last said in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Root {
    pub id: u64,
    pub activity: Timestamp,
}

#[derive(Debug, Default)]
pub struct Tree {
    pub nodes: HashMap<u64, Node>,
    /// The branch with the latest reply first.
    pub roots: Vec<Root>,
}

/// Orders branches by their latest reply among those no newer than `as_of`, so that pages do
/// not shift while they are read; replies within a branch keep the order of time. A reply that
/// is not shown stays only where something is shown below it.
pub fn build(rows: &[Row], newest_first: bool, as_of: u64) -> Tree {
    let mut ordered: Vec<&Row> = rows.iter().collect();
    ordered.sort_by_key(|row| (row.at, row.id));
    let known: HashMap<u64, &Row> = ordered.iter().map(|row| (row.id, *row)).collect();
    // A parent has a smaller number than its replies, so going backwards sees replies first.
    let mut by_number: Vec<&Row> = ordered.clone();
    by_number.sort_by_key(|row| std::cmp::Reverse(row.id));
    let mut below: HashMap<u64, (u64, bool, Option<Timestamp>)> = HashMap::new();
    for row in &by_number {
        let (replies, any, latest) = below.get(&row.id).copied().unwrap_or_default();
        let own = (row.shown && row.id <= as_of).then_some(row.at);
        let latest = latest.max(own);
        if let Some(parent) = row.parent {
            let held = below.entry(parent).or_default();
            held.0 += replies + u64::from(row.shown);
            held.1 |= any || row.shown;
            held.2 = held.2.max(latest);
        }
        below.insert(row.id, (replies, any, latest));
    }
    let mut tree = Tree::default();
    let kept = |row: &Row| row.shown || below.get(&row.id).is_some_and(|held| held.1);
    for row in &ordered {
        if !kept(row) || row.parent.is_some_and(|parent| !known.contains_key(&parent)) {
            continue;
        }
        let (replies, _, latest) = below.get(&row.id).copied().unwrap_or_default();
        tree.nodes.insert(
            row.id,
            Node {
                row: **row,
                depth: 0,
                replies,
                children: Vec::new(),
            },
        );
        match row.parent {
            Some(parent) => {
                if let Some(parent) = tree.nodes.get_mut(&parent) {
                    parent.children.push(row.id);
                }
            }
            None => {
                if let Some(activity) = latest {
                    tree.roots.push(Root { id: row.id, activity });
                }
            }
        }
    }
    tree.roots
        .sort_by_key(|root| std::cmp::Reverse((root.activity, root.id)));
    if newest_first {
        for node in tree.nodes.values_mut() {
            node.children.reverse();
        }
    }
    let mut walk: Vec<(u64, usize)> = tree
        .nodes
        .values()
        .filter(|node| node.row.parent.is_none())
        .map(|node| (node.row.id, 0))
        .collect();
    while let Some((id, depth)) = walk.pop() {
        if let Some(node) = tree.nodes.get_mut(&id) {
            node.depth = depth;
            walk.extend(node.children.iter().map(|child| (*child, depth + 1)));
        }
    }

    tree
}

impl Tree {
    /// The reply and everything kept below it, in reading order.
    pub fn branch(&self, id: u64) -> Vec<u64> {
        let mut found = Vec::new();
        let mut waiting = vec![id];
        while let Some(id) = waiting.pop() {
            if let Some(node) = self.nodes.get(&id) {
                found.push(id);
                waiting.extend(node.children.iter().rev());
            }
        }

        found
    }

    /// From the root down to the reply, itself included; empty if it is not in the tree.
    pub fn path(&self, id: u64) -> Vec<u64> {
        let mut path = Vec::new();
        let mut at = self.nodes.get(&id);
        while let Some(node) = at {
            path.push(node.row.id);
            at = node.row.parent.and_then(|parent| self.nodes.get(&parent));
        }
        path.reverse();

        path
    }

    /// Everything, branch by branch, as the thread is read from top to bottom.
    pub fn reading_order(&self) -> Vec<u64> {
        self.roots.iter().flat_map(|root| self.branch(root.id)).collect()
    }

    /// The siblings around a reply, itself among them: `reach` on either side.
    pub fn around(&self, id: u64, reach: usize) -> Vec<u64> {
        let Some(node) = self.nodes.get(&id) else {
            return Vec::new();
        };
        let siblings: Vec<u64> = match node.row.parent.and_then(|parent| self.nodes.get(&parent)) {
            Some(parent) => parent.children.clone(),
            None => return vec![id],
        };
        let at = siblings.iter().position(|sibling| *sibling == id).unwrap_or(0);

        siblings[at.saturating_sub(reach)..(at + reach + 1).min(siblings.len())].to_vec()
    }
}
