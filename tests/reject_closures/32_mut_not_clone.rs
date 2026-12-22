fn main() {
    let mut n = 1;
    let f = || n += 1;
    let g = f.clone();
}
