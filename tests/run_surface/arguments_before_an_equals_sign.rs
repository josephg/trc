// Generic arguments that end right before a `=`: what is read as one sign, `>=` or `>>=`, is two.
struct N<const K: usize>;
fn n<const K: usize>() -> N<K> { N::<K> }
#[derive(Debug)] struct S<T=Vec<u8>, U: Into<Vec<u8>>=Vec<u8>>(T, U);
trait A { type I<X: Into<Vec<u8>>>; const C: Option<u8>=None; const D: Vec<Vec<u8>>=Vec::new(); }
struct B; impl A for B { type I<X: Into<Vec<u8>>>=Vec<X>; }
type T<X>=Vec<X>;
fn conditions(x: Option<Vec<u8>>, mut l: Vec<Option<u8>>) -> (bool, bool, u32, bool) {
    let a = if let None::<Vec<u8>>=x { true } else { false };
    let b = if let Some::<u8>(_)|None::<u8>=l[0] { true } else { false };
    let mut n = 0;
    while let Some::<Option<u8>>(_)=l.pop() { n += 1; }
    let c = matches!(l.pop(), None::<Option<u8>>) && if let <Option<u8>>::None=l.pop().flatten() { true } else { false };
    (a, b, n, c)
}
fn otherwise(x: Option<Vec<u8>>) -> u8 { let None::<Vec<u8>>=x else { return 1 }; 2 }
macro_rules! m { ($t:ty=$e:expr) => { { let x: $t=$e; x } }; }
fn main() {
    println!("{:?} {:?}", conditions(None, vec![Some(1), None]), conditions(Some(vec![]), vec![None]));
    println!("{} {}", otherwise(None), otherwise(Some(vec![])));
    if let N::<2>=n::<2>() { println!("two"); }
    let N::<{ 1 + 2 }>=n::<3>();
    let s: S<Vec<u8>>=S(vec![1], vec![2]); let t: T<Vec<u8>>=vec![]; let i: <B as A>::I<Vec<u8>>=vec![vec![3]];
    println!("{s:?} {t:?} {i:?} {:?} {:?} {:?}", B::C, B::D, m!(Vec<Vec<u8>>=vec![vec![4]]));
    let (mut c, d) = (16u8, 2u8); c>>=1; println!("{c} {} {}", c>>1>=d, c as u32>=8);
}
