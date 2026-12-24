fn f(x: u8) {
    use x as _; //~ ERROR
}
fn main() { f(1); }
