fn f<F: for<#[allow(unused)] 'a> Fn(&'b u8)>(f: F) {}
fn main() {}
