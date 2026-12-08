#[cfg(test)]
use std::cell::Cell;

#[cfg(test)]
thread_local! {
    static COUNTED: Cell<u64> = const { Cell::new(0) };
    static HELD_PEAK: Cell<usize> = const { Cell::new(0) };
    static LAID_OUT: Cell<u64> = const { Cell::new(0) };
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

/// Notes that a page was laid out.
#[cfg(test)]
pub(crate) fn laid_out() {
    LAID_OUT.with(|laid| laid.set(laid.get() + 1));
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn laid_out() {}

/// Runs `run` and returns its value with how many pages were laid out on the calling thread
/// while it ran.
#[cfg(test)]
pub(crate) fn measure_layouts<T>(run: impl FnOnce() -> T) -> (T, u64) {
    let before = LAID_OUT.with(Cell::get);
    let value = run();
    (value, LAID_OUT.with(Cell::get) - before)
}

/// Notes how many bytes a read holds at this moment.
#[cfg(test)]
pub(crate) fn held(bytes: impl FnOnce() -> usize) {
    let bytes = bytes();
    HELD_PEAK.with(|peak| peak.set(peak.get().max(bytes)));
}

#[cfg(not(test))]
#[inline(always)]
pub(crate) fn held(_bytes: impl FnOnce() -> usize) {}

/// Runs `run` and returns its value with the most bytes `held` noted while it ran.
#[cfg(test)]
pub(crate) fn measure_held<T>(run: impl FnOnce() -> T) -> (T, usize) {
    let before = HELD_PEAK.with(|peak| peak.replace(0));
    let value = run();
    let peak = HELD_PEAK.with(|peak| peak.replace(before));
    (value, peak)
}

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
