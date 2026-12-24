fn main() {
    match (1, 2) {
        (ref x, 3) | (x, _) => { //~ ERROR
            let _ = x;
        }
    }
}
