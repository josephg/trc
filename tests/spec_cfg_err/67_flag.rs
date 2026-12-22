// E0425: a flag turns something off
// flags: --cfg on --cfg 'k="v"'
#[cfg(not(on))] fn f() {}
#[cfg(k = "w")] fn g() {}
#[cfg(k = "v")] fn h() {}
#[cfg(on)] fn i() {}
fn main() {
    i(); h();
    f(); //~
}
