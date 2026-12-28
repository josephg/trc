// The end of `OK` is not looked for behind the `impl`: the blocks there were read twice.
struct S;
impl S {
    const OK: () = assert!(1 < 8) fn len() -> usize { 1 } //~ ERROR expected one of
}
fn unused() -> i32 {
    let c = |x: i32| x;
    c(5) + {
        fn g() -> i32 {
            1
        }
        g()
    }
}
struct End;
fn main() {
    S::len();
}
