use anyhow::{Result, ensure};
use std::{
    cell::Cell,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

pub type Progress<'a> = dyn Fn(&'static str, usize) + Sync + 'a;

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

pub(super) struct Reporter<'a> {
    callback: &'a Progress<'a>,
    pub stop: &'a Cancellation,
    last: Cell<Option<(&'static str, usize)>>,
}

impl<'a> Reporter<'a> {
    pub fn new(callback: &'a Progress<'a>, stop: &'a Cancellation) -> Self {
        Self {
            callback,
            stop,
            last: Cell::new(None),
        }
    }
    pub fn step(&self, phase: &'static str, percent: usize) -> Result<()> {
        self.stop.check()?;
        if self.last.replace(Some((phase, percent))) != Some((phase, percent)) {
            (self.callback)(phase, percent);
            self.stop.check()?;
        }
        Ok(())
    }
}
