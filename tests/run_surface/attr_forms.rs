#![feature(stmt_expr_attributes)]
// Attributes in all their forms, before all that may have them; what a cfg cuts out may have any.
#![allow(dead_code, clippy::all, unused_macros, reason = "a test")]
#![warn(rustdoc::broken_intra_doc_links,)]
#[inline] #[must_use = "a"] pub(crate) const unsafe extern "C" fn f() -> u8 { 1 }
#[track_caller] #[cold] #[deprecated(since = "1", note = "b",)] #[inline(never,)] fn g() -> u8 { 2 }
#[non_exhaustive] #[deprecated = "a"] #[must_use] pub struct S { pub union: u8 }
#[non_exhaustive] #[derive()] enum E { #[non_exhaustive] A { macro_rules: u8 }, B }
#[used] static mut X: u8 = 3;
#[macro_export(local_inner_macros)] macro_rules! q { () => { 4 } }
#[inline] #[cfg(any())] struct Out;
#[non_exhaustive(what)] #[nothing] #[cfg(any())] trait Gone {}
#[cfg_attr(all(), inline, must_use)] fn h() -> u8 { 5 }
#[test] #[ignore = "a"] #[should_panic(expected = "a")] fn t() {}
macro_rules! with { ($(#[$m:meta])* $n:literal) => { $(#[$m])* #[deprecated(note = $n)] fn made() -> u8 { 6 } } }
with!(#[inline] #[doc = "a"] "b");
macro_rules! item { ($i:item) => { #[inline] $i } }
item!(fn passed() -> u8 { 7 });
#[no_mangle] #[used] static Y: u8 = 1;
#[allow(deprecated)]
macro_rules! block { () => { #[allow(unused)] { 1i32 } } }
#[deprecated = concat!("a", "b")] fn old() {}
fn main() {
    old(); let b = block!().abs(); assert!(b == 1);
    #[allow(unused, reason = "b")] let c = #[inline] || 8;
    #[expect(unused_variables)] let d = #[inline(always)] move |x: u8| x;
    let s = S { union: 9 };
    assert!(unsafe { f() + X } == 4 && g() + q!() == 6 && h() == 5 && made() == 6 && passed() == 7 && c() == 8 && s.union == 9 && Y == 1);
    assert!((#[allow(unused)] 1, 2).0 == [#[cfg(any())] 0, #[allow(unused)] 1][0]);
    let _ = (E::A { macro_rules: 1 }, E::B);
}
