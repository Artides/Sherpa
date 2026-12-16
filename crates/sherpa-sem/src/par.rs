//! Work spread over threads with results in input order (FS-SEM-57).

use std::num::NonZeroUsize;

/// The most threads the engine's own computations use; the environment variable
/// `SHERPA_WORKERS` lowers or raises it.
pub const DEFAULT_WORKERS: usize = 4;

/// How many threads to use: `SHERPA_WORKERS` when it is a positive number, else the smaller of
/// [`DEFAULT_WORKERS`] and the machine's parallelism.
#[must_use]
pub fn workers() -> usize {
    std::env::var("SHERPA_WORKERS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| *n > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(1, NonZeroUsize::get)
                .min(DEFAULT_WORKERS)
        })
}

/// `f` applied to every item, on up to [`workers`] threads; the results are in the items'
/// order, so the outcome does not depend on how the work was spread.
pub fn map<T, R, F>(items: &[T], f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    let n = workers().min(items.len());
    if n <= 1 {
        return items.iter().map(&f).collect();
    }
    let chunk = items.len().div_ceil(n);
    std::thread::scope(|scope| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|part| {
                let f = &f;
                scope.spawn(move || part.iter().map(f).collect::<Vec<R>>())
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| match h.join() {
                Ok(v) => v,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    })
}
