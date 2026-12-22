// E0308: a mistake in something that is on
#[cfg(off)] fn f() -> i32 { true }
#[cfg(not(off))] fn f() -> i32 { true } //~
fn main() {
    f();
}
