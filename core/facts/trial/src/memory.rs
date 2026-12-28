//! What the allocator of the compiler wants from `core/src/memory.rs`, by what the system's allocator has.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

static MAPS: AtomicUsize = AtomicUsize::new(0);

pub struct Stretch(&'static mut [u128]);
impl Stretch {
    pub fn start(self) -> *mut u8 {
        self.0.as_mut_ptr().cast()
    }
}
/// New memory, all 0. So large a piece the allocator leaves to the system, so this does not come back to it.
pub fn reserve_kept(bytes: usize) -> Stretch {
    MAPS.fetch_add(1, Relaxed);
    Stretch(vec![0; bytes / size_of::<u128>()].leak())
}
/// How many pieces there are.
#[cfg(test)]
pub fn maps() -> usize {
    MAPS.load(Relaxed)
}
