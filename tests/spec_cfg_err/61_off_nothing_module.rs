// -: an attribute at the end of a module
mod a {
    fn f() {}
    #[cfg(off)] //~
}
fn main() {}
