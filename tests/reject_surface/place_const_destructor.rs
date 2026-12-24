struct S;
impl Drop for S { fn drop(&mut self) {} }
const fn f() {
    let _a = 1;
    let _s = S; //~ ERROR destructor of `S`
}
fn main() { f() }
