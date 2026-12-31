// What `impl FnMut(&u8)` in an alias says holds for every lifetime, also if the alias has lifetimes of its own; std has such a one.
#![feature(type_alias_impl_trait)]
type Two<'a> = std::iter::Map<std::slice::Split<'a, u8, impl FnMut(&u8) -> bool + 'static>, impl FnMut(&[u8]) -> usize + 'static>;
#[define_opaque(Two)]
fn two(x: &[u8]) -> Two<'_> {
    // Closures would hold the lifetime of `x`.
    fn is_one(b: &u8) -> bool {
        *b == 1
    }
    fn len(part: &[u8]) -> usize {
        part.len()
    }
    x.split(is_one).map(len)
}
struct Holds<T: FnMut(&u8) -> bool>(T);
type One = Holds<impl FnMut(&u8) -> bool + 'static>;
#[define_opaque(One)]
fn one() -> One {
    Holds(|b| *b == 1)
}
fn main() {
    println!("{:?} {}", two(&[1, 2, 1]).collect::<Vec<_>>(), one().0(&1));
    println!("{:?}", std::env::split_paths("/a:/b").collect::<Vec<_>>());
}
