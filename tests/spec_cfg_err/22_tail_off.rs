// E0308: the value of a fn is off
fn f() -> i32 { //~
    #[cfg(off)] { 1 }
} //~
fn main() {
    f();
}
