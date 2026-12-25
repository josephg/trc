// `no_main`, `linkage`, `link_section`, `cfg_eval`, `rustc_must_implement_one_of`.
#![feature(linkage, cfg_eval, rustc_attrs, cfg_target_object_format)]
#![cfg_attr(not(target_arch = "wasm32"), no_main)]
#![allow(internal_features)]
#[linkage = "weak"] pub static W: u32 = 5;
#[linkage = "weak_odr"] fn inner() -> u32 { 6 }
#[cfg_attr(target_object_format = "mach-o", link_section = "__DATA,__mine")]
#[cfg_attr(not(target_object_format = "mach-o"), link_section = ".mine")]
static mut S: u32 = 7;
#[cfg_eval] #[derive(Debug)] struct E { #[cfg(any())] a: u8, #[cfg(all())] b: u8 }
#[rustc_must_implement_one_of(eq, neq)]
trait Equal { fn eq(&self, o: &Self) -> bool { !self.neq(o) } fn neq(&self, o: &Self) -> bool { !self.eq(o) } }
impl Equal for u8 { fn eq(&self, o: &u8) -> bool { *self == *o } }
impl Equal for i8 { fn neq(&self, o: &i8) -> bool { *self != *o } }
fn body(argc: i32) {
    unsafe { S += 1; }
    println!("{argc} {W} {} {} {:?}", inner(), unsafe { S }, E { b: 1 });
    println!("{} {}", Equal::neq(&1u8, &2), Equal::eq(&1i8, &1));
}
#[cfg(not(target_arch = "wasm32"))]
#[no_mangle]
extern "C" fn main(argc: i32, _: *const *const u8) -> i32 { body(argc); 0 }
#[cfg(target_arch = "wasm32")]
fn main() { body(1) }
