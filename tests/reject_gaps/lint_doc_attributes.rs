#![deny(invalid_doc_attributes)]
#![doc(html_root_url = "x", test(no_crate_inject, attr(deny(warnings))))]
#![doc(test(run))] //~ ERROR unknown `doc(test)` attribute `run`
#![doc(test = "a")] //~ ERROR `#[doc(test(...)]` takes a list of attributes
/// Text.
#[doc(hidden, alias = "g")] pub fn f() {}
#[doc(hiden)] pub fn g() {} //~ ERROR unknown `doc` attribute `hiden`
#[doc(a::b)] pub fn h() {} //~ ERROR unknown `doc` attribute `a::b`
#[doc(html_no_source)] pub fn i() {} //~ ERROR this attribute can only be applied at the crate level
fn main() {}
