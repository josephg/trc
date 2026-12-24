use std::cell::*; use std::sync::atomic::*;
struct W<T>(T); unsafe impl<T> Sync for W<T> {}
static S: AtomicU32 = AtomicU32::new(3);
static P: W<*mut u32> = W(S.as_ptr());
const C: Cell<u32> = Cell::new(4);
const G: u32 = Cell::new(5).get();
const R: u32 = { let c = Cell::new(1); c.get() };
struct RefC(u32); impl RefC { const fn new(x: u32) -> Self { RefC(x) } const fn m(&mut self) -> u32 { self.0 += 1; self.0 } }
const Y: u32 = RefC::new(1).m();
const fn len(x: &[u8]) -> usize { let p = x.as_ptr(); let e = unsafe { p.add(x.len()) }; unsafe { e.offset_from(p) as usize } }
const L: usize = len(b"hello");
static ARR: [u32; 4] = [1, 2, 3, 4];
static MID: W<*const u32> = W(unsafe { (&raw const ARR as *const u32).add(2) });
static LATE: W<*const u32> = W(unsafe { (&raw const LATER as *const u32).add(4) });
static LATER: [u32; 4] = [G; 4];
const NN: std::ptr::NonNull<u32> = std::ptr::NonNull::new(&raw const S as *mut u32).unwrap();
const Z: *const [u8; 0] = unsafe { std::ptr::dangling::<[u8; 0]>().add(5) };
fn main() { unsafe { println!("{} {G} {R} {Y} {L} {} {:?} {}", *P.0, *MID.0, C, *NN.as_ptr()); let _ = (LATE.0, Z); } }
