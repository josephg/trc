#[optimize(size)] //~ ERROR the `optimize` attribute is an experimental feature
fn f() {}
fn main() { f(); }
