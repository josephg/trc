// Safe fns with `#[target_feature]`: called without `unsafe` where the features are there.
#[cfg(target_arch = "aarch64")]
mod x {
    #[target_feature(enable = "crc")]
    pub fn one(x: u32) -> u32 { x + 1 }
    #[target_feature(enable = "crc,aes")]
    pub fn both(x: u32) -> u32 { one(x) + [1u32, 2].iter().map(|y| one(*y)).sum::<u32>() }
    // `sha3` comes with `sha2`, that with `neon`.
    #[target_feature(enable = "sha2")]
    pub fn less(x: u32) -> u32 { x * 2 }
    #[cfg_attr(all(), target_feature(enable = "sha3"))]
    pub fn more(x: u32) -> u32 { less(x) + 1 }
}
#[cfg(target_arch = "x86_64")]
mod x {
    #[target_feature(enable = "bmi1")]
    pub fn one(x: u32) -> u32 { x + 1 }
    #[target_feature(enable = "bmi1,aes")]
    pub fn both(x: u32) -> u32 { one(x) + [1u32, 2].iter().map(|y| one(*y)).sum::<u32>() }
    #[target_feature(enable = "sse4.1")]
    pub fn less(x: u32) -> u32 { x * 2 }
    #[cfg_attr(all(), target_feature(enable = "avx2"))]
    pub fn more(x: u32) -> u32 { less(x) + 1 }
}
#[cfg(target_arch = "wasm32")]
mod x {
    #[target_feature(enable = "simd128")]
    pub fn one(x: u32) -> u32 { x + 1 }
    #[target_feature(enable = "simd128,tail-call")]
    pub fn both(x: u32) -> u32 { one(x) + [1u32, 2].iter().map(|y| one(*y)).sum::<u32>() }
    #[target_feature(enable = "simd128")]
    pub fn less(x: u32) -> u32 { x * 2 }
    #[cfg_attr(all(), target_feature(enable = "relaxed-simd"))]
    pub fn more(x: u32) -> u32 { less(x) + 1 }
}
// These the target has, which makes no difference.
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse2"))]
fn plain(x: u32) -> u32 { x + 5 }
struct S(u32);
impl S {
    #[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))]
    #[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse"))]
    fn get(&self) -> u32 { self.0 }
}
trait T { unsafe fn t(&self) -> u32; }
impl T for S {
    #[cfg_attr(target_arch = "aarch64", target_feature(enable = "neon"))]
    #[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse2"))]
    unsafe fn t(&self) -> u32 { plain(self.0) }
}
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "sha3"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "avx2"))]
fn pointer() -> fn(u32) -> u32 { plain }
#[cfg(not(target_arch = "wasm32"))]
fn pointer1() -> fn(u32) -> u32 { unsafe { pointer() } }
#[cfg(target_arch = "wasm32")]
fn pointer1() -> fn(u32) -> u32 { pointer() }
fn main() {
    // SAFETY: they use nothing special.
    unsafe { println!("{} {} {}", x::both(3), x::more(4), S(3).t()); }
    println!("{} {}", unsafe { plain(1) }, unsafe { S(7).get() });
    let f: unsafe fn(u32) -> u32 = x::one;
    let g: fn(u32) -> u32 = pointer1();
    println!("{} {}", unsafe { f(1) }, g(2));
}
