#[ffi_const] //~ ERROR the `ffi_const` attribute is an experimental feature
fn f() {}
fn main() { f() }
