// E0451: a macro of the module that makes a literal, used outside
mod a {
    pub struct S { x: i32 }
    macro_rules! make { ($e:expr) => { $crate::a::S { x: $e } } } //~
    pub(crate) use make;
    pub fn ok() -> i32 { make!(1).x }
}
fn main() {
    a::ok();
    let _s = a::make!(1); //~
}
