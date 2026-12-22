struct W(&'static str); impl std::ops::Deref for W { type Target = str; fn deref(&self) -> &str { self.0 } } fn f(_: &mut str) {} fn main() { f(&mut W("a")); }
