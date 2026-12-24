fn main() {
    let f = || { let x = i32::MIN; -x }; //~ ERROR
    f();
}
