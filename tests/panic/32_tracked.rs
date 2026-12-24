//! A fn with `#[track_caller]` takes in one without: that tells its own place, not that of the caller.
fn plain(v: &[u32], i: usize) -> u32 { v[i] + 1 }
#[track_caller] fn mixed(v: &[u32], i: usize, o: Option<u32>) -> u32 { let x = plain(v, i); x + o.unwrap() }
#[track_caller] fn outer(v: &[u32], i: usize) -> u32 { mixed(v, i, Some(1)) + plain(v, i + 3) }
fn main() { let v = [1, 2, 3]; println!("{}", outer(&v, std::hint::black_box(0))); }
