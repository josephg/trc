#[repr(C, align(8))]
struct A(u8);
#[repr(C)]
struct B(A);
#[repr(C, packed)]
struct C { //~ ERROR
    b: B,
}
fn main() {}
