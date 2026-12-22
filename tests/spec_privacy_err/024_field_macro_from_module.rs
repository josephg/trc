// E0616: a macro of the module, used outside: privacy goes by the place of use
mod a {
    pub struct S { x: i32 }
    pub fn s() -> S { S { x: 1 } }
    macro_rules! get { ($s:expr) => { $s.x } } //~
    pub(crate) use get;
    pub fn ok() -> i32 { get!(s()) }
}
fn main() {
    a::ok();
    let _y = a::get!(a::s()); //~
}
