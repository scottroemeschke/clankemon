//! Does the same for many clankemon, on half of the processor, so that you can keep working.

use std::{
    num::NonZero,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

/// The results are in the same order as `items`.
pub fn each<T: Sync, R: Send>(items: &[T], does: impl Fn(&T) -> R + Sync) -> Vec<R> {
    at_once(thread::available_parallelism().map_or(1, NonZero::get).div_ceil(2), items, does)
}

/// The same with another number of threads, such as for what mostly waits.
pub fn at_once<T: Sync, R: Send>(threads: usize, items: &[T], does: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    thread::scope(|scope| {
        for _ in 0..threads.min(items.len()) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else { return };
                    let result = does(item);
                    done.lock().expect("no other thread failed").push((index, result));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no thread failed");
    done.sort_by_key(|(index, _)| *index);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_stays() {
        let items: Vec<_> = (0..500).collect();
        assert_eq!(each(&items, |x| x * 2), items.iter().map(|x| x * 2).collect::<Vec<_>>());
        assert!(each(&[], |x: &u8| *x).is_empty());
    }
}
