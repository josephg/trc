// E0603: a macro of the module that calls a private fn by `$crate`, used outside
mod a {
    fn f() {}
    macro_rules! call { () => { $crate::a::f() } } //~
    pub(crate) use call;
    pub fn ok() { call!() }
}
fn main() {
    a::ok();
    a::call!(); //~
}
