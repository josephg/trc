use crate::{traits::Show, types::E};
impl<A: Show, B: Show> Show for (A, B) { fn show(&self) -> i64 { self.0.show() * 100 + self.1.show() } }
impl Show for E { fn show(&self) -> i64 { match self { E::A => 0, E::B(n) => n.show() } } }
