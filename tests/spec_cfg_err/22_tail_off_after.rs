// E0308: the value of a fn is off, with a statement before it
fn f() -> i32 { //~
    let _a = 1;
    #[cfg(off)] { 1 }
}
fn main() {
    f();
}
