// In `find` a choice without a jump sets one local if the test says no and another if it says yes. `locate`, which has
// it, is taken in, and there the choice is made of jumps again.
use std::sync::atomic::{AtomicPtr, Ordering::Relaxed};

type Find = fn(u8, *const u8, *const u8) -> Option<*const u8>;
static AFTER: AtomicPtr<()> = AtomicPtr::new(std::ptr::null_mut());

fn after(b: u8, from: *const u8, to: *const u8) -> Option<*const u8> {
    let mut p = from;
    while p < to {
        unsafe {
            if *p == b {
                return Some(p);
            }
            p = p.add(1);
        }
    }
    None
}
unsafe fn distance(p: *const u8, start: *const u8) -> usize {
    unsafe { usize::try_from(p.offset_from(start)).unwrap_unchecked() }
}
fn search(l: &[u8], mut f: impl FnMut(*const u8, *const u8) -> Option<*const u8>) -> Option<usize> {
    let start = l.as_ptr();
    let p = f(start, unsafe { start.add(l.len()) })?;
    Some(unsafe { distance(p, start) })
}
fn find(b: u8, l: &[u8]) -> Option<usize> {
    search(l, |from, to| unsafe { std::mem::transmute::<*mut (), Find>(AFTER.load(Relaxed))(b, from, to) })
}
#[inline]
fn locate(l: &[u8], b: u8, at: (usize, usize)) -> (usize, usize) {
    (at.0, find(b, &l[at.1..]).map_or(l.len(), |i| at.1 + i + 1))
}

struct Lines<'a> {
    l: &'a [u8],
    last: usize,
}
impl Lines<'_> {
    #[inline(never)]
    fn step(&mut self, b: u8, at: (usize, usize)) -> bool {
        let line = locate(self.l, b, at);
        self.last = line.1;
        line.1 < self.l.len()
    }
}

fn main() {
    AFTER.store(after as *mut (), Relaxed);
    let mut lines = Lines { l: b"one\ntwo\nthree", last: 0 };
    for at in [0, 4, 7, 8, 13] {
        println!("{} {}", lines.step(b'\n', (0, at)), lines.last);
    }
}
