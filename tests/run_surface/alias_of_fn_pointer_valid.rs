fn a() { for x in std::env::split_paths("a") { drop(x); } }
fn b(s: &std::ffi::OsStr) -> Vec<std::path::PathBuf> { std::env::split_paths(s).collect() }
fn main() {}
