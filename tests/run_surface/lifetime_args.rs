// Lifetimes given to fns: only those that are not known from the arguments alone can be.
trait Tr<'a> { fn t<'b: 'b>(&self, x: &'b u8) -> u8 { *x } }
struct S<'a>(&'a u8);
impl<'x> Tr<'x> for S<'x> {}
impl<'x> S<'x> {
    fn early<'a: 'a, 'b>(&self, x: &'a u8) -> &'a u8 where 'b: 'b { x }
    fn late<'a>(&self, x: &'a u8) -> &'a u8 { x }
    fn new<'q, T>(t: &'x u8, _: T) -> Self where 'q: 'q { S(t) }
}
fn ret<'a>() -> &'a str { "r" }
fn bound<'a, T: Clone + 'a>(t: &T) -> T { t.clone() }
fn wh<'a, T>(t: T) -> T where T: Tr<'a> { t }
fn mixed<'a, 'b: 'b, T>(_: &'a u8, t: &'b T) -> &'b T { t }
fn none<T>(t: T) -> T { t }
fn by<'b, 'c>(f: impl for<'a> Fn(&'a u8, S<'b>) -> u8, x: &'c u8) -> u8 where 'c: 'c { f(x, S(&1)) }
fn use_by<'b, 'c>(x: &'c u8) -> u8 { by::<'b, 'c>(|a, s| *a + *s.0, x) }
fn main() {
    // Those of a list within another.
    assert!(none::<S<'static>>(S(&3)).0 == &3 && None::<S<'_>>.is_none() && *Some::<S<'static>>(S(&2)).unwrap().0 == 2 && use_by(&4) == 5);
    let v = 5;
    let s = S::<'static>(&7);
    assert!(*s.early::<'static, 'static>(&1) == 1 && *S::early::<'_, '_>(&s, &v) == 5);
    assert!(*s.late(&v) == 5 && s.t::<'_>(&v) == 5);
    assert!(ret::<'static>() == "r" && ret() == "r" && bound::<'static, u8>(&3) == 3);
    assert!(*wh::<'static, _>(S(&4)).0 == 4 && *mixed(&1, &2) == 2);
    assert!(*S::new::<'static, Vec1<'_>>(&9, Vec1(&1)).0 == 9 && none::<&'static u8>(&1) == &1);
    let f = ret::<'static>; assert!(f().len() == 1);
}
struct Vec1<'a>(#[allow(dead_code)] &'a u8);
