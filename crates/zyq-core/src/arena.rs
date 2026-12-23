//! Instance arena: weak registry, slot reuse and deterministic teardown.
//!
//! Heap objects register a weak reference when they are allocated. Live
//! temporaries are freed by normal `Rc` destruction; the registry prunes dead
//! slots and reuses them. At teardown, every object still alive (cycles, host
//! handles) has its contents cleared deterministically, which breaks cycles
//! without a garbage collector.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

/// Objects whose contents can be released at deterministic teardown.
pub trait Clearable {
    fn clear_contents(&self);
}

#[derive(Default)]
pub struct Arena {
    slots: RefCell<Vec<Option<Weak<dyn Clearable>>>>,
    allocations: Cell<u64>,
    reuses: Cell<u64>,
}

impl Arena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<T: Clearable + 'static>(&self, rc: &Rc<T>) {
        let dyn_rc: Rc<dyn Clearable> = rc.clone();
        let weak = Rc::downgrade(&dyn_rc);
        drop(dyn_rc);
        let mut slots = self.slots.borrow_mut();
        let mut free = None;
        for (index, slot) in slots.iter_mut().enumerate() {
            match slot {
                Some(existing) if existing.strong_count() == 0 => {
                    *slot = None;
                    free.get_or_insert(index);
                }
                None => {
                    free.get_or_insert(index);
                }
                Some(_) => {}
            }
        }
        let reused = free.is_some();
        match free {
            Some(index) => {
                slots[index] = Some(weak);
                if reused {
                    self.reuses.set(self.reuses.get() + 1);
                }
            }
            None => slots.push(Some(weak)),
        }
        self.allocations.set(self.allocations.get() + 1);
    }

    /// Clears every object still registered. Cycles are broken here.
    pub fn teardown(&self) {
        let slots = std::mem::take(&mut *self.slots.borrow_mut());
        for slot in slots.into_iter().flatten() {
            if let Some(obj) = slot.upgrade() {
                obj.clear_contents();
            }
        }
        self.slots.borrow_mut().clear();
    }

    pub fn live_objects(&self) -> usize {
        self.slots
            .borrow()
            .iter()
            .flatten()
            .filter(|weak| weak.strong_count() > 0)
            .count()
    }

    pub fn slot_count(&self) -> usize {
        self.slots.borrow().len()
    }

    pub fn allocations(&self) -> u64 {
        self.allocations.get()
    }

    pub fn reuses(&self) -> u64 {
        self.reuses.get()
    }
}
