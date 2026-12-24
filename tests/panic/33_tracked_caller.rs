//! The other way round: the place is that of the call of `mixed`, in a fn that is taken in as well.
fn plain(v: &[u32], i: usize) -> u32 { v[i] + 1 }
#[track_caller] fn mixed(v: &[u32], i: usize, o: Option<u32>) -> u32 { let x = plain(v, i); x + o.unwrap() }
fn between(v: &[u32], i: usize) -> u32 { mixed(v, i, v.get(i + 3).copied()) }
#[track_caller] fn outer(v: &[u32], i: usize) -> u32 { mixed(v, i, Some(1)) + between(v, i) }
fn main() { let v = [1, 2, 3]; println!("{}", outer(&v, std::hint::black_box(0))); }
