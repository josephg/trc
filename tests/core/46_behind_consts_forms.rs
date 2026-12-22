// The same for slices of it, methods, and constants of traits, impls and generic types: a table of all forms.
use std::ptr::eq; use std::sync::atomic::{AtomicU32, Ordering::*};
struct V { f: u32, g: (u16, [u8; 3]), h: AtomicU32 }
impl V { const fn me(&self) -> &V { self } fn at(&self) -> usize { self as *const V as usize } }
static X: [V; 3] = [V { f: 1, g: (2, [3, 4, 5]), h: AtomicU32::new(0) }, V { f: 6, g: (7, [8, 9, 10]), h: AtomicU32::new(0) }, V { f: 11, g: (12, [13, 14, 15]), h: AtomicU32::new(0) }];
static N: [u32; 4] = [1, 2, 3, 4]; static T: &str = "text of a static"; static B: V = V { f: 0, g: (0, [0; 3]), h: AtomicU32::new(0) };
trait Has { const A: &'static [V; 3]; const S: &'static [V]; const N: &'static [u32; 4] = &N; fn all() -> usize { assert!(eq(&Self::A[1], &X[1]) && eq(&Self::A[1].f, &X[1].f) && eq(&Self::S[2].g.1[1], &X[2].g.1[1]) && eq(&Self::N[3], &N[3]) && eq(&(*Self::A)[2], &X[2])); Self::A.len() } }
struct P; impl Has for P { const A: &'static [V; 3] = &X; const S: &'static [V] = &X; }
struct Q<T>(T); impl<T> Has for Q<T> { const A: &'static [V; 3] = P::A; const S: &'static [V] = <P as Has>::S; const N: &'static [u32; 4] = &N; }
impl<T: Has> Q<T> { const IN: &'static V = &T::A[1]; const TWO: &'static &'static [V; 3] = &T::A; fn it(&self) { assert!(eq(&Self::IN.g, &X[1].g) && eq(&*Self::IN, &X[1]) && eq(&Self::TWO[2].g.1, &X[2].g.1) && eq(&T::S[0].h, &X[0].h) && eq(&T::A[1..][0], &X[1])); } }
fn f<H: Has>() { let a: &'static u32 = &H::A[2].f; let b: &'static [V] = &H::S[1..]; let c: &'static [u8] = &H::A[0].g.1[..2]; assert!(eq(a, &X[2].f) && eq(b.as_ptr(), &X[1]) && b.len() == 2 && eq(c.as_ptr(), &X[0].g.1[0]) && c == [3, 4]); }
macro_rules! forms { ($($c:ident)*) => { $( {
    assert!(eq(&$c[0], &X[0]) && eq(&$c[2], &X[2]) && eq(&$c[1].f, &X[1].f) && eq(&(*$c)[1], &X[1]) && eq(&($c)[1], &X[1]) && eq(&(&$c[1]).g.1[2], &X[1].g.1[2]) && eq(&*&$c[1], &X[1]));
    assert!(eq($c[1..].as_ptr(), &X[1]) && eq((&$c[1..]).as_ptr(), &X[1]) && $c[1..].len() == 2 && eq(&$c[1..][1], &X[2]) && eq($c[..].as_ptr(), &X[0]) && eq($c.as_ptr(), &X[0]));
    for (i, x) in $c.iter().enumerate() { assert!(eq(x, &X[i])); } for (i, x) in $c[1..].iter().enumerate() { assert!(eq(x, &X[i + 1])); } let mut n = 0; for x in $c { assert!(eq(x, &X[n])); n += 1; }
    assert!($c[1].at() == X[1].at() && eq($c[2].me(), &X[2]) && eq($c.first().unwrap(), &X[0]) && eq($c[0].g.1.as_ptr(), &X[0].g.1[0]) && eq($c[1].me().me(), &X[1]) && eq($c[2].g.1[1..].as_ptr(), &X[2].g.1[1]));
    let old = X[1].h.load(Relaxed); $c[1].h.fetch_add(1, Relaxed); let r = &$c[1].h; r.fetch_add(1, Relaxed); (&$c[1]).h.fetch_add(1, Relaxed); $c.get(1).unwrap().h.fetch_add(1, Relaxed); $c[1..][0].h.fetch_add(1, Relaxed); assert!(X[1].h.load(Relaxed) == old + 5);
    let V { g: (ref a, [_, ref b, _]), .. } = $c[1]; assert!(eq(a, &X[1].g.0) && eq(b, &X[1].g.1[1])); match &$c[2] { V { f, h, .. } => { h.store(4, Relaxed); assert!(eq(f, &X[2].f) && X[2].h.load(Relaxed) == 4); } }
} )* } }
const A: &[V; 3] = &X; const S: &[V] = &X; const PA: &[V; 3] = <P as Has>::A;
const ONE: &V = &B; const TWO: &&V = &ONE; const THREE: &&&V = &TWO; const RAW: *const V = &B; const STR: &str = T; const TUP: (&V, &[u32]) = (&B, &N); const ARR: [&V; 2] = [&B, &X[1]]; const OPT: Option<&V> = Some(&B);
fn main() {
    forms! { A S PA }
    assert!(eq(&ONE.f, &B.f) && eq(&(*ONE).f, &B.f) && eq(&*ONE, &B) && eq(ONE, &B) && eq(&TWO.f, &B.f) && eq(&(**TWO).g.1[1], &B.g.1[1]) && eq(&***THREE, &B) && eq(&THREE.g, &B.g) && eq(*TWO, &B) && eq(unsafe { &(*RAW).g }, &B.g));
    assert!(eq(&TUP.0.f, &B.f) && eq(&TUP.1[2], &N[2]) && eq(TUP.1[1..].as_ptr(), &N[1]) && eq(&ARR[1].f, &X[1].f) && eq(&*ARR[0], &B) && eq(ARR[1].me(), &X[1])); if let Some(V { g, .. }) = OPT { assert!(eq(g, &B.g)); }
    ONE.h.store(1, Relaxed); (&ONE.h).fetch_add(1, Relaxed); let r = &(**TWO).h; r.fetch_add(1, Relaxed); let r = &ARR[0].h; r.fetch_add(1, Relaxed); let r = &TUP.0.h; r.fetch_add(1, Relaxed); assert!(B.h.load(Relaxed) == 5);
    assert!(eq(STR.as_bytes().as_ptr(), T.as_bytes().as_ptr()) && eq(&STR.as_bytes()[3], &T.as_bytes()[3]) && eq(STR.as_bytes()[5..].as_ptr(), &T.as_bytes()[5]));
    macro_rules! m { ($e:expr) => { $e } } macro_rules! k { ($($t:tt)*) => { S[1] $($t)* } } assert!(eq(&m!(A[1]), &X[1]) && eq(&m!(S)[2], &X[2]) && eq(&k!(.g.1[2]), &X[1].g.1[2]) && eq(&m!(*ONE), &B) && eq(&m!(ONE.f), &B.f));
    assert!(P::all() == 3 && Q::<u8>::all() == 3 && Q::<&str>::all() == 3); Q(P).it(); Q(Q(1u8)).it(); f::<P>(); f::<Q<u64>>();
}
