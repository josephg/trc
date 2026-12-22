// Atomic types: every operation on every width, orderings, pointers and bools, statics.
use core::sync::atomic::*;
use core::sync::atomic::Ordering::*;

extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i64) { let mut b = [0u8; 20]; let mut n = 0; let mut u = x.unsigned_abs(); loop { b[n] = b'0' + (u % 10) as u8; n += 1; u /= 10; if u == 0 { break; } } if x < 0 { unsafe { putchar(45); } } while n > 0 { n -= 1; unsafe { putchar(b[n] as i32); } } unsafe { putchar(10); } }

static COUNT: AtomicUsize = AtomicUsize::new(5);
static FLAG: AtomicBool = AtomicBool::new(true);
static SMALL: [AtomicU8; 3] = [AtomicU8::new(1), AtomicU8::new(2), AtomicU8::new(255)];
struct Two { a: u8, b: AtomicI16, c: AtomicI64 }

macro_rules! all { ($($A:ident $t:ident)*) => { $( {
    let vals: [$t; 6] = [0, 1, 7, $t::MAX, $t::MIN, $t::MAX / 3];
    for i in 0..6 { for j in 0..6 {
        let (x, y) = (vals[i], vals[j]);
        let a = $A::new(x);
        p(a.fetch_add(y, SeqCst) as i64); p(a.fetch_sub(x, Relaxed) as i64);
        p(a.fetch_and(x, Acquire) as i64); p(a.fetch_or(y, Release) as i64); p(a.fetch_xor(x, AcqRel) as i64);
        p(a.fetch_nand(y, SeqCst) as i64); p(a.fetch_max(x, SeqCst) as i64); p(a.fetch_min(y, Relaxed) as i64);
        p(a.swap(x, AcqRel) as i64);
        match a.compare_exchange(y, 3, SeqCst, Relaxed) { Ok(v) => {  p(v as i64); } Err(v) => { p(-7); p(v as i64); } }
        match a.compare_exchange(x, 9, Acquire, Acquire) { Ok(v) => {  p(v as i64); } Err(v) => { p(-7); p(v as i64); } }
        p(a.load(Relaxed) as i64); a.store(x, Release); p(a.load(Acquire) as i64); a.store(y, SeqCst); p(a.load(SeqCst) as i64); a.store(x, Relaxed);
        p(a.into_inner() as i64);
    } }
} )* } }

fn many(m: &AtomicU32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> u32 {
    // Many values alive around the instructions with fixed registers.
    let (g, h, i, j) = (a * 2, b * 3, c * 5, d * 7);
    let x = m.fetch_add(a, SeqCst);
    let y = match m.compare_exchange(x + a, e + f, SeqCst, SeqCst) { Ok(v) => v, Err(v) => v + 1000 };
    let z = m.swap(g + h, SeqCst);
    x + y * 2 + z * 3 + a + b + c + d + e + f + g + h + i + j
}

fn main() {
    all! { AtomicI8 i8 AtomicU8 u8 AtomicI16 i16 AtomicU16 u16 AtomicI32 i32 AtomicU32 u32 AtomicI64 i64 AtomicU64 u64 }
    let u = AtomicUsize::new(3); p(u.fetch_add(4, SeqCst) as i64); p(u.fetch_max(100, SeqCst) as i64); p(u.load(SeqCst) as i64);
    let u = AtomicIsize::new(-3); p(u.fetch_sub(4, SeqCst) as i64); p(u.fetch_min(-100, SeqCst) as i64); p(u.load(SeqCst) as i64);
    COUNT.fetch_add(2, Relaxed); p(COUNT.load(SeqCst) as i64);
    for s in 0..3 { p(SMALL[s].fetch_add(1, SeqCst) as i64); p(SMALL[s].load(SeqCst) as i64); }
    for i in 0..4 { for j in 0..4 {
        let (x, y) = (i & 1 != 0, i & 2 != 0); let z = j & 1 != 0;
        FLAG.store(x, SeqCst);
        p(FLAG.fetch_and(y, SeqCst) as i64); p(FLAG.fetch_or(z, SeqCst) as i64); p(FLAG.fetch_nand(y, SeqCst) as i64); p(FLAG.fetch_xor(x, SeqCst) as i64); p(FLAG.swap(y, SeqCst) as i64);
        p(FLAG.compare_exchange(z, x, SeqCst, SeqCst).is_ok() as i64); p(FLAG.load(SeqCst) as i64);
    } }
    let t = Two { a: 1, b: AtomicI16::new(-2), c: AtomicI64::new(-3) };
    p(t.b.fetch_add(5, SeqCst) as i64); p(t.c.fetch_sub(5, SeqCst) as i64); p(t.b.load(SeqCst) as i64); p(t.c.load(SeqCst) as i64); p(t.a as i64);
    let mut v = [1, 2, 3];
    let q = AtomicPtr::new(&mut v[0] as *mut i32);
    p(unsafe { *q.fetch_ptr_add(2, SeqCst) } as i64); p(unsafe { *q.load(SeqCst) } as i64); p(unsafe { *q.fetch_byte_sub(4, SeqCst) } as i64); p(unsafe { *q.load(SeqCst) } as i64);
    p(q.swap(core::ptr::null_mut(), SeqCst).is_null() as i64); p(q.load(SeqCst).is_null() as i64);
    let mut m = AtomicU32::new(10); *m.get_mut() += 1;
    p(many(&m, 1, 2, 3, 4, 5, 6) as i64); p(m.load(SeqCst) as i64);
    p(m.fetch_update(SeqCst, SeqCst, |x| if x < 100 { Some(x * 2) } else { None }).is_ok() as i64); p(m.load(SeqCst) as i64);
    fence(SeqCst); fence(Acquire); fence(Release); fence(AcqRel); compiler_fence(SeqCst);
    p(core::mem::align_of::<AtomicU64>() as i64); p(core::mem::size_of::<AtomicBool>() as i64);
}
