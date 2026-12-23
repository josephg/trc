use std::future::Future;
struct T; fn m<F: Future>(_: impl FnMut() -> F) {}
fn main() { let t = T; m(async move || { let _t = &t; }); }
