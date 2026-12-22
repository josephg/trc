//@ a.rs
pub struct Node { pub v: i64, pub next: &'static Node, pub f: fn(i64) -> i64 }
pub static A: Node = Node { v: 1, next: &B, f: plus };
static B: Node = Node { v: 2, next: &C, f: |x| x * 3 };
pub static C: Node = Node { v: 3, next: &A, f: plus };
fn plus(x: i64) -> i64 { x + 100 }
pub static LONELY: [i64; 3] = [7, 8, 9];
pub static VIA: &&[i64; 3] = &&LONELY;
pub static ME: Me = Me { me: &ME, n: LONELY[1] }; pub struct Me { pub me: &'static Me, pub n: i64 }
pub const START: &Node = &B;
pub const SUM: i64 = LONELY[0] + LONELY[2];
pub static mut CNT: i64 = 5; pub static mut CP: P = P(&raw mut CNT); pub struct P(pub *mut i64);
pub trait K { const N: i64; const NODE: &'static Node = &A; } impl K for u8 { const N: i64 = 8; } impl K for u16 { const N: i64 = 16; const NODE: &'static Node = &C; }
pub fn prom<T: K>() -> &'static [i64; 2] { &[T::N, 1] }
pub fn five() -> &'static i64 { &5 }
pub fn blk<T: K>() -> i64 { const { assert!(T::N > 2); T::N * 7 + LONELY[2] } }
pub fn at<T: K>() -> &'static Node { const { T::NODE.next } }
#[macro_export] macro_rules! here { ($t:ty) => { const { &<$t as $crate::K>::N } } }
//@ b.rs: a
pub static FAR: &a::Node = &a::A;
pub static ONLY: &a::Me = &a::ME;
pub static OWN: a::Node = a::Node { v: 50, next: &a::C, f: twice }; fn twice(x: i64) -> i64 { x * 2 }
pub struct Mine; impl a::K for Mine { const N: i64 = a::SUM; const NODE: &'static a::Node = &OWN; }
pub fn both<T: a::K>() -> i64 { a::blk::<T>() + a::prom::<T>()[0] + *const { &(T::N + 1) } }
//@ main.rs: a b io
static M: [&a::Node; 3] = [&a::A, &a::C, b::FAR];
static SELF: a::Node = a::Node { v: 9, next: &SELF, f: b::OWN.f };
const D: i64 = a::LONELY[1] * 2; static L: &[i64; 3] = &a::LONELY;
struct Z; impl a::K for Z { const N: i64 = 3; }
fn walk(mut n: &a::Node, k: i64) { let mut i = 0; while i < k { io::n((n.f)(n.v)); n = n.next; i += 1; } }
fn main() {
    walk(&a::A, 4); walk(a::START, 2); walk(b::FAR, 1); walk(&SELF, 2); walk(b::OWN.next, 1);
    io::n(M[0] as *const a::Node as usize as i64 - M[2] as *const a::Node as usize as i64); io::n((M[1].next as *const a::Node == M[0] as *const a::Node) as i64);
    io::n(a::VIA[1] + D + L[2]); io::n((L as *const [i64; 3] == *a::VIA as *const [i64; 3]) as i64); io::n(a::ME.me.me.n + b::ONLY.n);
    unsafe { *a::CP.0 += 1; a::CNT *= 2; io::n(*a::CP.0); }
    io::n(a::prom::<u8>()[0]); io::n(a::prom::<Z>()[0] + a::prom::<b::Mine>()[0]); io::n(*a::five()); io::n(a::blk::<u16>()); io::n(b::both::<Z>()); io::n(b::both::<b::Mine>());
    io::n(a::at::<u8>().v); io::n(a::at::<u16>().v); io::n(a::at::<b::Mine>().v); io::n(*a::here!(u16)); io::n(const { a::LONELY[0] + SELF.v });
}
//@ expected
101
6
103
101
6
103
101
18
18
103
0
1
33
1
16
12
8
19
5
121
37
154
2
1
3
16
16
