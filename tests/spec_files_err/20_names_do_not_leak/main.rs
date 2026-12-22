// E0425: items of the root are not in scope in a file
mod a;
fn helper() {}
fn main() { helper(); a::f(); }
