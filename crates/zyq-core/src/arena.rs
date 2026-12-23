//! Instance arena: weak registry, amortized slot reuse and teardown.
//!
//! Heap objects register a weak reference when they are allocated. Live
//! temporaries are freed by normal `Rc` destruction; the registry reclaims
//! dead slots and reuses them. At teardown, every object still alive
//! (cycles, host handles) has its contents cleared deterministically, which
//! breaks cycles without a garbage collector.
//!
//! ## ARCH-01: bounded registration cost
//!
//! Scanning every slot on every registration was O(slots) and potentially
//! quadratic. The registry now keeps a free list filled by an *amortized*
//! scan: while the table is small (≤ 1024 slots) a scan is cheap and runs on
//! each registration; beyond that, a scan runs only after at least
//! `slots` registrations, so its cost is paid for by the registrations in
//! between (amortized O(1)). The scan frequency is accounted by
//! [`Arena::scans`].
//!
//! Verified guarantees (see tests): the allocation counter is monotonic,
//! temporaries are reclaimed by `Rc`, dead slots are reused, cycles are
//! destroyed at teardown.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// Objects whose contents can be released at deterministic teardown.
pub trait Clearable {
    fn clear_contents(&self);

    /// Approximate live heap size, used by the accounted memory limit.
    fn heap_size(&self) -> usize {
        0
    }
}

#[derive(Default)]
struct ArenaState {
    slots: Vec<Option<Weak<dyn Clearable>>>,
    free: Vec<usize>,
    pending: usize,
    threshold: usize,
}

#[derive(Default)]
pub struct Arena {
    state: RefCell<ArenaState>,
    allocations: Cell<u64>,
    reuses: Cell<u64>,
    scans: Cell<u64>,
}

impl Arena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<T: Clearable + 'static>(&self, rc: &Rc<T>) {
        let dyn_rc: Rc<dyn Clearable> = rc.clone();
        let weak = Rc::downgrade(&dyn_rc);
        drop(dyn_rc);
        let mut state = self.state.borrow_mut();
        state.pending += 1;
        let threshold = state.threshold.max(1024);
        if state.slots.len() <= 1024 || state.pending >= threshold {
            state.pending = 0;
            state.threshold = state.slots.len().max(1024);
            self.scans.set(self.scans.get() + 1);
            let ArenaState { slots, free, .. } = &mut *state;
            for (index, slot) in slots.iter_mut().enumerate() {
                if slot.as_ref().is_some_and(|weak| weak.strong_count() == 0) {
                    *slot = None;
                    free.push(index);
                }
            }
        }
        match state.free.pop() {
            Some(index) => {
                state.slots[index] = Some(weak);
                self.reuses.set(self.reuses.get() + 1);
            }
            None => state.slots.push(Some(weak)),
        }
        self.allocations.set(self.allocations.get() + 1);
    }

    /// Clears every object still registered. Cycles are broken here.
    pub fn teardown(&self) {
        let slots = {
            let mut state = self.state.borrow_mut();
            state.free.clear();
            std::mem::take(&mut state.slots)
        };
        for slot in slots.into_iter().flatten() {
            if let Some(obj) = slot.upgrade() {
                obj.clear_contents();
            }
        }
        self.state.borrow_mut().slots.clear();
    }

    pub fn live_objects(&self) -> usize {
        self.state
            .borrow()
            .slots
            .iter()
            .flatten()
            .filter(|weak| weak.strong_count() > 0)
            .count()
    }

    /// Approximate live heap bytes of registered objects.
    pub fn live_bytes(&self) -> usize {
        self.state
            .borrow()
            .slots
            .iter()
            .flatten()
            .filter_map(Weak::upgrade)
            .map(|object| object.heap_size())
            .sum()
    }

    pub fn slot_count(&self) -> usize {
        self.state.borrow().slots.len()
    }

    pub fn allocations(&self) -> u64 {
        self.allocations.get()
    }

    pub fn reuses(&self) -> u64 {
        self.reuses.get()
    }

    pub fn scans(&self) -> u64 {
        self.scans.get()
    }
}
