// Fragments that a macro takes and does not use may be all that such a fragment can be.
macro_rules! items { ($($x:item)*) => {} }
macro_rules! exprs { ($($x:expr),* $(,)?) => { 0 } }
macro_rules! types { ($($x:ty),*) => { 1 } }
macro_rules! blocks { ($($x:block)* $(> $n:tt)?) => { 2 } }
macro_rules! twice { ($e:expr) => { exprs!($e, $e) }; ($a:expr; $b:expr) => { $b } }
items! {
    #[path = "nowhere"] mod gone { fn f() {} }
    /// Documented.
    #[inline] pub fn g<T: Clone>(x: &T) -> T where T: Copy { x.clone() }
    pub(crate) const N: usize = { 1 + 2 };
    impl<T> Tr for T { type A = u8; }
    use a::{b, c as d};
    other! { any thing }
    macro_rules! m { () => {} }
}
fn main() {
    println!("{}", exprs!(#[allow(unused)] 1, |x| x + 1, async { 1 }, if let Some(x) = y { x } else { 1 }, a..=b, ..,
        S { a: 1, ..d }, 'a: loop { break 'a }, return, &raw const x, f(#[cfg(x)] 1), (x as u8) < 3, format!("{}", 1), -1, !x?, [0; 3], unsafe { f() }));
    println!("{}", types!(u8, &'static dyn Fn(u8) -> u8, impl A + 'a, [u8; { 3 }], fn(x: u8, ...) -> !, <A as B>::C, dyn A + B, (), _, for<'a> fn(&'a u8), m!(x)));
    println!("{}", blocks!({ let x = 1; x } {} { loop {} } {} > 1) < 3 || true);
    println!("{} {}", twice!(1 + 1), twice!({ let _ = 1; }; 5));
}
