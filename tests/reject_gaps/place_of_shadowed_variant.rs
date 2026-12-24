fn main() {
    match Some(1) {
        None @ _ => {} //~ ERROR
    }
}
