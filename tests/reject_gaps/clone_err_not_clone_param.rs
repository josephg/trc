// rustc: error[E0308]: mismatched types
fn f<T>(x: &T) -> T { x.clone() }
