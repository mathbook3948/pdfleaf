#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
thread_local! {
    static COUNTED: Cell<u64> = const { Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn add(units: usize) {
    COUNTED.with(|counted| counted.set(counted.get().saturating_add(units as u64)));
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn add(_units: usize) {}

#[cfg(test)]
pub(crate) fn add_with(units: impl FnOnce() -> usize) {
    add(units());
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn add_with(_units: impl FnOnce() -> usize) {}

#[cfg(test)]
pub(crate) fn add_product(first: usize, second: usize) {
    add(first.saturating_mul(second));
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn add_product(_first: usize, _second: usize) {}

/// Runs `run` and returns its value with the units of work counted by `add` while it ran.
///
/// Only work done on the calling thread is counted.
#[cfg(test)]
pub(crate) fn measure<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = COUNTED.with(Cell::get);
    let value = run();
    (value, COUNTED.with(Cell::get) - before)
}

#[cfg(test)]
#[path = "work.test.rs"]
mod tests;
