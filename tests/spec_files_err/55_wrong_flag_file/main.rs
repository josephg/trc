// E0425: with `--cfg on` the other file is loaded, which lacks `f`
// flags: --cfg on
#[cfg_attr(on, path = "on.rs")] mod a;
fn main() {
    a::f(); //~
}
