// `#[inline(always)]` beside `#[target_feature]`, in either order: called with the feature and, as nothing is inlined there, without.
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "dotprod"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse4.2"))]
#[inline(always)]
fn inner(x: u32) -> u32 { x * 3 }
#[inline(always)]
#[cfg_attr(target_arch = "aarch64", target_feature(enable = "dotprod"))]
#[cfg_attr(target_arch = "x86_64", target_feature(enable = "sse4.2"))]
fn outer(x: u32) -> u32 { inner(x) + 1 }
fn main() {
    #[allow(unused_unsafe)]
    let n = unsafe { outer(std::hint::black_box(5)) };
    println!("{n}");
}
