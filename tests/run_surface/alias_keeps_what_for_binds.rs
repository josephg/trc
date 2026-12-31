#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)]
// The bounds of an opaque type in an alias or an impl keep what a `for<..>` binds.
use std::{iter, path::Path, slice};
pub type Parts<'a> = iter::Map<slice::Split<'a, u8, impl FnMut(&u8) -> bool + 'static>, impl FnMut(&[u8]) -> &'_ Path + 'static>;
#[define_opaque(Parts)]
fn parts(of: &[u8]) -> Parts<'_> {
    fn is_end(&b: &u8) -> bool {
        b == b':'
    }
    fn path(part: &[u8]) -> &Path {
        Path::new(std::str::from_utf8(part).unwrap())
    }
    of.split(is_end).map(path)
}
struct Kept<'a>(Parts<'a>);
impl<'a> Iterator for Kept<'a> {
    type Item = &'a Path;
    fn next(&mut self) -> Option<&'a Path> {
        self.0.next()
    }
}
trait Picks {
    type With: for<'a> Fn(&'a (u8, String)) -> &'a String;
    fn with(self) -> Self::With;
}
impl Picks for usize {
    type With = impl for<'a> Fn(&'a (u8, String)) -> &'a String;
    fn with(self) -> Self::With {
        move |of| {
            assert!(self == 3);
            &of.1
        }
    }
}
fn main() {
    let text = String::from("/usr/bin:/bin");
    let all: Vec<_> = Kept(parts(text.as_bytes())).collect();
    println!("{all:?}");
    println!("{}", 3usize.with()(&(1, "one".into())));
}
