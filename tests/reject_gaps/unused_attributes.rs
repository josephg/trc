// Attributes that do nothing: a second one, levels for no lint, `#[inline]` of a fn with a symbol of its own.
#![deny(unused_attributes)]
#![allow(dead_code)]

#[inline]
#[inline(never)] //~ ERROR unused attribute
fn a() {}

#[allow()] //~ ERROR unused attribute
fn b() {}

#[allow(reason = "x")] //~ ERROR unused attribute
fn c() {}

#[inline] //~ ERROR `#[inline]` is ignored on externally exported functions
#[unsafe(export_name = "unused_attributes_d")]
fn d() {}

#[inline(never)]
#[unsafe(no_mangle)]
fn unused_attributes_e() {}

#[doc(alias = "A")]
#[doc(alias("B", "A"))] //~ ERROR doc alias is duplicated
struct F;

#[allow(non_ascii_idents)] //~ ERROR allow(non_ascii_idents) is ignored unless specified at crate level
fn g() {}

#[must_use]
#[inline]
#[must_use] //~ ERROR unused attribute
fn h() -> u8 {
    1
}

fn main() {}
