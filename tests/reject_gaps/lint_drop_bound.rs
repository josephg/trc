#![deny(drop_bounds, dyn_drop)]
fn a<T: Drop>(_: T) {} //~ ERROR bounds on `Drop` are most likely incorrect
fn b<T>(_: T) where T: Sized + std::ops::Drop {} //~ ERROR bounds on `Drop` are most likely incorrect
fn c(_: impl Drop) {} //~ ERROR bounds on `Drop` are most likely incorrect
fn d(_: &dyn Drop) {} //~ ERROR types that do not implement `Drop` can still have drop glue
struct S;
impl Drop for S { fn drop(&mut self) {} }
fn e() -> impl Drop { S }
fn main() { let _x = e(); a(S); b(S); c(S); d(&S); }
