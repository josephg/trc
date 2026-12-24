fn main() {
    let top = 9;
    match 5 {
        0..=top => {} //~ ERROR
        _ => {}
    }
}
