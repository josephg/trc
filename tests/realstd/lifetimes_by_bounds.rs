// A lifetime that is used only by what a bound says of a parameter, and lists that end in `>>`.
trait Kind<'a> { type Value; }
struct Ref;
impl<'a> Kind<'a> for Ref { type Value = &'a str; }
struct Tagged<'a, K: Kind<'a>>(K::Value);
struct Union<'a, T, L, R = L> where T: 'a, L: Iterator<Item = &'a T>, R: Iterator<Item = &'a T> { left: L, right: R }
struct Nested<T, U = Vec<Vec<T>>>(T, U);
trait Held { type Of<'a, T: 'a> where Self: 'a; fn of<'a, T: 'a>(&'a self, x: T) -> Self::Of<'a, T>; }
impl Held for String { type Of<'a, T: 'a> = (&'a str, T); fn of<'a, T: 'a>(&'a self, x: T) -> (&'a str, T) { (self, x) } }
type Pair<'a, T: Clone + 'a> = (&'a T, Option<Option<T>>);
type Bounded<T> where T: std::fmt::Debug = Vec<T>;
struct Sized4<const N: usize = 4, const NEG: i8 = -1, const YES: bool = true, const C: char = 'c'>([u8; N]);
fn main() {
    let t: Tagged<'_, Ref> = Tagged("tag");
    let n: Nested<u8> = Nested(1, vec![vec![2]]);
    println!("{} {} {:?}", t.0, n.0, n.1);
    let u = Union { left: [1, 2].iter(), right: [3].iter() };
    println!("{}", u.left.chain(u.right).sum::<i32>());
    println!("{:?}", "held".to_string().of(5));
    let p: Pair<'_, u8> = (&3, Some(Some(4)));
    let b: Bounded<u8> = vec![5];
    println!("{p:?} {b:?} {}", Sized4::<4>([0; 4]).0.len());
}
