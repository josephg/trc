// rustc: error[E0277]: the trait bound `A: Clone` is not satisfied
macro_rules! st { ($t:ident) => { #[derive(Copy)] struct $t(i64); }; } st!(A); fn main() {}
