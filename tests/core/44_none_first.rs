// A variant whose type is settled only later, by what follows: its tag, and the value that stands for `None`, depend on that type.
#[derive(Clone, Copy, PartialEq, Debug)] enum E3 { A, B, C }
#[derive(Clone, Copy, PartialEq, Debug)] struct Big { a: u64, b: [u64; 3] }
#[derive(Clone, Copy, PartialEq, Debug)] enum Tree<T> { Leaf, Node(T, u8), Two { x: T, y: T } }
use Tree::*;
#[derive(Clone, PartialEq)] struct F<T> { o: Option<T>, n: u8 }
fn same<T: PartialEq>(a: T, b: T) -> bool { a == b }
fn pass<T>(a: T) -> T { a }
fn first<T>(a: T, _: T) -> T { a }
#[inline(never)] fn none<T>(o: &Option<T>) -> bool { match *o { None => true, Some(_) => false } }
macro_rules! forms { ($($m:ident $t:ty, $v:expr, $w:expr;)*) => { $( mod $m { use super::*;
    fn q1() -> Option<$t> { let v = None?; Some(v) }
    fn q2(f: bool) -> Option<$t> { let v = if f { None } else { Some($v) }?; Some(v) }
    fn q3() -> Option<$t> { let mut v = Some($w)?; v = None?; Some(v) }
    fn r1() -> Result<$t, u8> { let v = Err(7)?; Ok(v) }
    fn r2() -> Result<u8, $t> { let e: $t = $v; let v = Err(e)?; Ok(v) }
    pub fn all() {
        let lo = 0x5a5a5a5au32;
        assert!(q1() == None && q2(true) == None && q2(false) == Some($v) && q3() == None && r1() == Err(7) && r2() == Err($v));
        let a = None == Some($v); let b = None != Some($v); let c = Some($v) == None; let d = None == None::<$t>; assert!(!a && b && !c && d);
        let e = { let x = None; let y = x == Some($v); (x, y) }; assert!(!e.1 && none(&e.0) && e.0 != Some($w));
        let mut m = None; let n = none(&m); let i = matches!(m, None); let j = if let Some(_) = m { 1 } else { 2 }; let k = match m { None => 3, Some(_) => 4 }; m = Some($v); assert!(n && i && j == 2 && k == 3 && m == Some($v));
        let g = None::<$t>.is_none(); let mut z: Option<$t> = None; let h = z.is_none(); let l = z.replace($v); assert!(g && h && l.is_none() && z.take() == Some($v) && z.is_none());
        let v = None.unwrap_or($v); let u = None.or(Some($v)).unwrap(); let w = None.map_or($w, |x: $t| x); assert!(v == $v && u == $v && w == $w);
        assert!(!same(None, Some($v)) && !same(Some($w), None) && same(None, None::<$t>) && first(None, Some($v)) == None && pass(None) != Some($v));
        let s = F { o: None, n: 9 }; let sn = s.n; let so = s.o == Some($v); assert!(sn == 9 && !so && F { o: None, n: 1 } != F { o: Some($v), n: 1 });
        let f = |b: bool| if b { None } else { Some($v) }; let fa = f(true); let fb = f(false); assert!(fa == None && fb == Some($v));
        let f = |b| { if b { return None; } Some($v) }; assert!(none(&f(true)) && !none(&f(false))); let f = || None; let o: Option<$t> = f(); assert!(none(&o));
        let t = (None, 3u8); let tb = t.0 == Some($v); assert!(!tb && t.1 == 3); let ar = [None, Some($v), None]; assert!(none(&ar[0]) && ar[1] == Some($v) && none(&ar[2]));
        let nn = None; let nb = nn == Some(Some($v)); let ns = Some(None); let nc = ns == Some(Some($v)); assert!(!nb && !nc && none(&nn) && !none(&ns) && Some(None) != None::<Option<$t>> && ns != Some(Some($w)));
        let tr = Leaf; let ta = tr == Node($v, 1); let tb = Leaf == Two { x: $v, y: $w }; let tc = match Leaf::<$t> { Node(..) => 1, Leaf => 2, Two { x, .. } => (x == $v) as u8 + 5 }; assert!(!ta && !tb && tc == 2 && tr != Two { x: $w, y: $v });
        let mut lp = None; for _ in 0..3 { let was = lp == Some($v); lp = if was { None } else { Some($v) }; } assert!(lp == Some($v));
        let br = loop { if lo == 1 { break Some($v); } break None; }; assert!(br == None); let bl = { let o = None; if lo == 0 { Some($w) } else { o } }; assert!(bl.is_none());
        assert!(lo == 0x5a5a5a5a);
    } } )* fn main() { $( $m::all(); )* } } }
static X: u32 = 5; static Y: u32 = 6;
forms! {
    a u8, 0, 255; b u64, 1, u64::MAX; c bool, false, true; d char, '\0', '\u{10ffff}'; e &'static u32, &X, &Y; f &'static str, "", "xyz"; g E3, E3::A, E3::C;
    h Big, Big { a: 0, b: [0; 3] }, Big { a: 9, b: [1, 2, 3] }; i (u8, bool), (0, false), (255, true); j (), (), (); k Option<bool>, None::<bool>, Some(true); l Option<&'static u32>, None::<&'static u32>, Some(&X);
    m f64, 0.0, 1.5; n [&'static u8; 2], [&1, &2], [&3, &4]; o u128, 0, u128::MAX; p Option<Option<E3>>, Some(None::<E3>), None::<Option<E3>>; q std::cmp::Ordering, std::cmp::Ordering::Less, std::cmp::Ordering::Greater;
    r &'static [u8], &[1u8][1..], &[1u8, 2][..]; s Tree<bool>, Leaf::<bool>, Two { x: true, y: false };
}
