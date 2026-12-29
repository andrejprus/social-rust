//! The order within one chunk of the feed. Time is the rule; favourites may be lifted to the
//! top of a chunk, as far as their share of it allows.

/// The orders a reader can choose.
pub const ORDERS: [&str; 2] = ["newest", "faves"];
/// How much of a page favourites may take, in percent.
pub const SHARES: [i64; 4] = [25, 50, 75, 100];

/// `items` come newest first. `place` is an item's favourite rank, 1 the highest and 0 none.
/// At most `share` percent of them are lifted, by rank and then by time; the rest keep their
/// order, so a chunk holds the same items in either order.
pub fn faves_first<T>(items: Vec<T>, place: impl Fn(&T) -> i64, share: i64) -> Vec<T> {
    let most = items.len() * usize::try_from(share.clamp(0, 100)).unwrap_or(0) / 100;
    let mut lifted: Vec<(i64, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(at, item)| Some((place(item), at)).filter(|(rank, _)| *rank > 0))
        .collect();
    lifted.sort_unstable();
    lifted.truncate(most);
    let mut items: Vec<Option<T>> = items.into_iter().map(Some).collect();
    let mut ordered: Vec<T> = lifted.iter().filter_map(|(_, at)| items[*at].take()).collect();
    ordered.extend(items.into_iter().flatten());

    ordered
}
