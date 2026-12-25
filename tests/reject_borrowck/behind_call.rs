fn f<F: FnMut(u8) -> bool>(f: F) { let f = &f;
 let _ = |i| !f(i); //~ cannot borrow `*f` as mutable, as it is behind a `&` reference
}
fn main() { f(|_| true); }
