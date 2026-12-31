#![crate_type = "lib"]
trait Raw<'a> { fn baz() {} }
impl<'a> Raw<'a> for () where (): Raw<'a> {}
pub fn f<'a>() where (): Raw<'a> { <() as Raw>::baz(); } //~ ERROR E0275
