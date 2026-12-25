fn main() {
    let x = Box::new([1, 2, 3]);
    let _ = x as Box<[i64]>; //~ ERROR
}
