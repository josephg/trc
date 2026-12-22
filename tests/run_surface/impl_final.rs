#![feature(impl_restriction, final_associated_functions)]
// Who may implement a trait, and fns that no impl replaces.
pub mod foo { pub mod bar { pub(crate) impl(self) trait Foo {} pub(crate) impl(super) trait Bar { final fn f(&self) -> u8 { 3 } fn g(&self) -> u8 { 1 } } pub impl(crate) trait Baz {} pub(crate) impl(in crate::foo::bar) unsafe trait Qux {}
 impl Foo for i16 {} impl Bar for i16 { fn g(&self) -> u8 { self.f() } } impl Baz for i16 {} unsafe impl Qux for i16 {} }
 impl bar::Bar for i8 {} impl bar::Baz for i8 {} fn x() { impl super::foo::bar::Bar for u32 {} } }
impl foo::bar::Baz for u8 {} fn main() { use foo::bar::Bar; assert!(1i16.g() == 3); }
