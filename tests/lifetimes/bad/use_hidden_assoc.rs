trait Tr { type Out; fn get(self) -> Self::Out; }
impl<'a> Tr for &'a String { type Out = &'a str; fn get(self) -> &'a str { self } }
fn call<T: Tr>(t: T) -> T::Out { t.get() }
fn main() { let mut s = String::from("a"); let r = call(&s);
 s.push('b');
 println!("{}", r); }
