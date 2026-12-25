// options: --check-cfg=cfg(docsrs,test) '--check-cfg=cfg(feature,values("std","a\"b"))' '--check-cfg=cfg(any_value,values(any()))' '--check-cfg=cfg(maybe,values(none(),"x"))' --cfg=active
// Expected: nothing is said.
#[cfg(any(docsrs, test, unix, windows, debug_assertions, panic = "unwind", target_os = "linux", target_arch = "wasm32", target_pointer_width = "16"))] pub fn a() {}
#[cfg(any(feature = "std", feature = "a\"b", any_value, any_value = "z", maybe, maybe = "x", target_feature = "avx2", r#test))] pub fn b() {}
#[cfg(false)] pub fn c() {}
// Not expected.
#[cfg(any(feature = "sdt", feature, docsrs = "1", maybe = "y", unknown, target_os = "linucks", unix = "x"))] pub fn d() {}
#[cfg(not(active))] pub fn e() {}
#[cfg(any(r#true, r#fn, r#async, r#other))] pub fn f() {}
#[cfg_attr(gone, inline)] pub fn g() -> bool { cfg!(also_gone) }
// What is behind one that does not hold is not looked at.
#[cfg(first)] #[cfg(second)] pub fn h() {}
#[cfg(false)] #[cfg(third)] #[cfg_attr(fourth, inline)] pub fn i() {}
// In a body, a field, a variant, an arm, a macro; once each.
macro_rules! m { ($($t:tt)*) => { $($t)* }; }
m! { #[cfg(in_macro)] pub fn j() {} }
pub struct S { #[cfg(in_field)] pub x: u8, pub y: u8 }
pub enum E { #[cfg(in_variant)] A, B }
pub fn k(e: E) -> u8 {
    #[cfg(in_body)] return 1;
    match e { #[cfg(in_arm)] E::A => 1, E::B => 2 }
}
// Allowed.
#[allow(unexpected_cfgs)] pub mod quiet { #[cfg(gone)] pub fn l() {} pub fn m() -> bool { cfg!(gone) } }
// The same name twice in one macro, and in arguments that a macro drops.
macro_rules! twice { () => { #[cfg(no)] pub fn n() {} #[cfg(not(no))] pub fn n() {} }; }
twice! {}
macro_rules! drops { ({ #[$a:meta] $($t:tt)* }) => { $($t)* }; ($($t:tt)*) => { drops!({ $($t)* }); }; }
drops! { #[cfg(not(dropped))] pub fn o() {} }
