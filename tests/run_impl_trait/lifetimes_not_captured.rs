// Before edition 2024 the result holds only what its bounds name, and nothing of `&self`.
#[derive(Clone, Copy)] struct In<'a, T>(&'a [T]);
impl<'a, T> In<'a, T> { fn iter(&self) -> impl Iterator<Item = &'a T> { let s = self.0; (0..s.len()).map(move |i| &s[i]) } }
struct P<'a, T>(In<'a, T>);
impl<'a, T> P<'a, T> { fn inner(&self) -> In<'a, T> { In(self.0.0) } fn iter(&self) -> impl Iterator<Item = &'a T> { self.inner().iter().map(|x| x) } fn inner_n(&self) -> impl Fn() -> usize + 'static { || 1 } }
fn main() { let v = [1, 2]; let i = { let p = P(In(&v)); p.iter() }; println!("{}", i.count()); let f = { let v = vec![1u8]; let p = P(In(&v)); let f = p.inner_n(); f }; println!("{}", f()); }
