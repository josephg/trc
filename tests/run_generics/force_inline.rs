#![feature(rustc_attrs)]
// Calls are ordinary ones; only a fn pointer of such a fn is an error.
struct S(u32);
impl S {
    #[rustc_force_inline = "small"]
    fn get(&self) -> u32 { self.0 }
}
#[rustc_force_inline]
fn twice(n: u32) -> u32 { n * 2 }
fn main() { println!("{} {}", twice(4), S(3).get()); }
