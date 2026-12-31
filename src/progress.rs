use anyhow::{Result, ensure};
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

pub type Progress<'a> = dyn Fn(&'static str, usize) + Sync + 'a;

/// Desktop jobs report the file they are reading separately from the
/// phase. File names never become permanent phase labels or CLI output.
pub enum Activity {
    Phase(&'static str, usize),
    File(Option<String>),
}
pub type ActivityListener<'a> = dyn Fn(Activity) + Sync + 'a;

const PENDING: u8 = 0;
const CANCELLED: u8 = 1;
const COMMITTING: u8 = 2;

/// A fresh handle for one processing run. Cancellation and the final rename
/// compete for the same state so an accepted request always protects both files.
#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicU8>);

impl Cancellation {
    /// Returns true only if this request stopped the job before the commit.
    pub fn cancel(&self) -> bool {
        self.0
            .compare_exchange(PENDING, CANCELLED, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire) == CANCELLED
    }
    pub fn is_committing(&self) -> bool {
        self.0.load(Ordering::Acquire) == COMMITTING
    }
    pub(super) fn check(&self) -> Result<()> {
        ensure!(!self.is_cancelled(), "Spracovanie bolo zrušené.");
        Ok(())
    }
    pub(super) fn start_commit(&self) -> Result<()> {
        let result =
            self.0
                .compare_exchange(PENDING, COMMITTING, Ordering::AcqRel, Ordering::Acquire);
        ensure!(
            result.is_ok(),
            "Spracovanie bolo zrušené alebo už skončilo."
        );
        Ok(())
    }
}

// A synchronous Blood call can span many route comparisons. Expose only
// the cancellation status of the current thread. Neither runtime receives
// an address into the other, and nested jobs restore the previous flag.
thread_local! {
    static ACTIVE: std::cell::RefCell<Option<Cancellation>> = const { std::cell::RefCell::new(None) };
}

#[unsafe(no_mangle)]
extern "C" fn measurement_poll_stop() -> u8 {
    ACTIVE
        .try_with(|active| {
            active.try_borrow().map_or(1, |flag| {
                flag.as_ref().is_some_and(Cancellation::is_cancelled).into()
            })
        })
        .unwrap_or(1)
}

impl Cancellation {
    pub(super) fn with_poll<T>(&self, run: impl FnOnce() -> T) -> T {
        struct Reset(Option<Cancellation>);
        impl Drop for Reset {
            fn drop(&mut self) {
                ACTIVE.replace(self.0.take());
            }
        }
        let _reset = Reset(ACTIVE.replace(Some(self.clone())));
        run()
    }
}

pub(super) struct Reporter<'a> {
    callback: &'a ActivityListener<'a>,
    pub stop: &'a Cancellation,
    last: Cell<Option<(&'static str, usize)>>,
}

impl<'a> Reporter<'a> {
    pub fn new(callback: &'a ActivityListener<'a>, stop: &'a Cancellation) -> Self {
        Self {
            callback,
            stop,
            last: Cell::new(None),
        }
    }
    pub fn file(&self, path: Option<&str>) -> Result<()> {
        self.stop.check()?;
        (self.callback)(Activity::File(path.map(str::to_owned)));
        self.stop.check()
    }

    pub fn step(&self, phase: &'static str, percent: usize) -> Result<()> {
        self.stop.check()?;
        if self.last.replace(Some((phase, percent))) != Some((phase, percent)) {
            (self.callback)(Activity::Phase(phase, percent));
            self.stop.check()?;
        }
        Ok(())
    }
}
