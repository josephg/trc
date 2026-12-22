// E0599: a method that is off
struct S;
impl S { #[cfg(off)] fn f(&self) {} fn g(&self) {} }
fn main() {
    S.g();
    S.f(); //~
}
