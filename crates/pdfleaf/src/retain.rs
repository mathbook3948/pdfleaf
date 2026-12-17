/// Keeps the items of `items` whose flag in `keep` is set, and every item past the end of `keep`.
pub(crate) fn retain_kept<T>(items: &mut Vec<T>, keep: &[bool]) {
    let mut flags = keep.iter().copied();
    items.retain(|_| flags.next().unwrap_or(true));
}

#[cfg(test)]
#[path = "retain.test.rs"]
mod tests;
