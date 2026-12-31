trait T {
    pub fn a(); //~ ERROR E0449
    pub const D: u8; //~ ERROR E0449
    const fn b(); //~ ERROR E0379
}
struct S;
impl T for S {
    pub fn a() {} //~ ERROR E0449
    pub const D: u8 = 1; //~ ERROR E0449
    const fn b() {} //~ ERROR E0379
}
#[repr(packed)]
struct P { a: u64, b: u32 }
fn main() {
    let p = P { a: 1, b: 2 };
    let _ = &p.a; //~ ERROR E0793
    let _ = &p.b; //~ ERROR E0793
}
fn f() {
    loop { let _ = || break; } //~ ERROR E0267
}
