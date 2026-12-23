use std::ops::Deref;
#[derive(Clone, Copy)] struct C(fn() -> bool); impl Deref for C { type Target = fn() -> bool; fn deref(&self) -> &Self::Target { &self.0 } }
struct F<T>(T); impl<T> Deref for F<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
fn main() { let o = Some(C(|| false)); println!("{} {}", o.map_or(true, |c| c()), F(|x: i32| x + 1)(4)); }
