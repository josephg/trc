struct S { a: u8 }
fn main() {
    let _n = core::mem::offset_of!(S, a);
    let _m = builtin # offset_of(S, a); //~ ERROR `builtin #` syntax is unstable
}
