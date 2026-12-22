// E0742: `pub(in ..)` of a child
mod a {
    pub(in crate::a::b) fn g() {} //~
    pub mod b { }
}
fn main() {}
