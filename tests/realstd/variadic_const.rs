// edition: 2024
#![feature(const_c_variadic, const_destruct, const_trait_impl)]
use std::ffi::VaList;
const unsafe extern "C" fn echo(mut ap: ...) -> i32 { unsafe { ap.next_arg() } }
const unsafe fn two(ap: &mut VaList) -> (f64, u8) { unsafe { (ap.next_arg(), *ap.next_arg::<*const u8>()) } }
const unsafe extern "C" fn mix(n: u64, mut ap: ...) -> (u64, i64, (f64, u8)) { unsafe { (n, ap.next_arg(), two(&mut ap)) } }
const A: i32 = unsafe { echo(3, 2, 1) };
const B: (u64, i64, (f64, u8)) = unsafe { mix(1, -2i64, 3.5f64, &4u8 as *const u8) };
fn main() { println!("{A} {B:?} {} {:?}", unsafe { echo(9) }, unsafe { mix(5, 6i64, 7.0, &8u8 as *const u8) }); }
