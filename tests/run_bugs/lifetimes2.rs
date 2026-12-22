// `for<'a>` of one bound ends at the `+`, that of a type in a `where` does not; attributes in it; `'r#static`.
#![allow(warnings)]
trait Foo<'a> { type Input; fn get(&self) -> i32 { 3 } }
impl<F: Fn(u32)> Foo<'_> for F { type Input = u32; }
trait Two<'a, 'b> {} impl Two<'_, '_> for i32 {}
fn one<F: for<'a> Foo<'a> + for<'a> Fn(&'a u8) -> &'a u8>(f: F) {}
fn two<F>(f: F) -> i32 where F: for<'a> Fn(<F as Foo<'a>>::Input) + for<'a> Foo<'a>, for<'a> &'a F: Copy + Same<'a, 'a> { f.get() }
trait Same<'a, 'b> {} impl<'a, 'b, T> Same<'a, 'b> for &'a T {}
fn attr<Q>(_: Q) where Q: for<#[allow(unused)] 'i> Fn(&'i [u32]) -> &'i u32 {}
const S: &'r#static str = "abc"; static T: &'static &'r#static [u8] = &(&[1u8, 2] as &[u8]);
fn main() { assert!(two(|_: u32| {}) == 3); assert!(S.len() + T.len() == 5); }
