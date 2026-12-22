// E0425: a flag with a value is no flag without one
// flags: --cfg 'k="v"'
#[cfg(k)] fn f() {}
#[cfg(k = "v")] fn g() {}
fn main() {
    g();
    f(); //~
}
